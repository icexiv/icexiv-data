use super::{
    Error, Exd, Exh, Language, Limits, Page, Row,
    exd::PageData,
    exh::{page_path, valid_sheet_name},
};
use crate::sqpack::{self, PackSource, SqPack};
use std::{collections::BTreeSet, fmt, future::Future};

/// Excel operations on a resource source, implemented by [`SqPack`].
pub trait Excel {
    type Source: PackSource;

    /// Open a sheet by its name relative to `exd/`, without an extension.
    /// This reads only the EXH. It does not require an EXL catalog or schema.
    fn open_sheet(
        &self,
        name: &str,
    ) -> impl Future<
        Output = Result<Sheet<'_, Self::Source>, AccessError<<Self::Source as PackSource>::Error>>,
    >;

    /// Read and parse `exd/root.exl`, without opening any sheets.
    fn sheet_catalog(
        &self,
    ) -> impl Future<Output = Result<Catalog, AccessError<<Self::Source as PackSource>::Error>>>;
}

impl<S: PackSource> Excel for SqPack<S> {
    type Source = S;

    async fn open_sheet(&self, name: &str) -> Result<Sheet<'_, S>, AccessError<S::Error>> {
        if !valid_sheet_name(name) {
            return Err(Error::InvalidSheetName.into());
        }
        let name = name.to_ascii_lowercase();
        let path = format!("exd/{name}.exh");
        let bytes = read(self, &path).await?;
        let header = Exh::parse(&bytes).map_err(|error| at(path.clone(), error))?;
        Ok(Sheet {
            pack: self,
            name,
            path,
            bytes,
            header,
        })
    }

    async fn sheet_catalog(&self) -> Result<Catalog, AccessError<S::Error>> {
        let path = "exd/root.exl";
        let bytes = read(self, path).await?;
        Catalog::parse(&bytes).map_err(|error| at(path.to_owned(), error))
    }
}

/// An EXH and its logical resource name. EXD pages are loaded on demand.
pub struct Sheet<'pack, S> {
    pack: &'pack SqPack<S>,
    name: String,
    path: String,
    bytes: Vec<u8>,
    header: Exh,
}

impl<S: PackSource> Sheet<'_, S> {
    /// The lowercased logical sheet name relative to `exd/`.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn header(&self) -> &Exh {
        &self.header
    }

    pub fn header_path(&self) -> &str {
        &self.path
    }

    /// The original EXH bytes, for example for a provenance digest.
    pub fn header_bytes(&self) -> &[u8] {
        &self.bytes
    }

    pub fn page_paths(
        &self,
        language: Language,
    ) -> Result<impl ExactSizeIterator<Item = String> + '_, Error> {
        self.header.check_language(language)?;
        Ok(self
            .header
            .pages()
            .iter()
            .map(move |page| page_path(&self.name, *page, language)))
    }

    /// Create a cursor over the declared pages in ascending start-ID order.
    /// This validates the language without reading any pages.
    pub fn pages(&self, language: Language) -> Result<SheetPages<'_, S>, Error> {
        self.header.check_language(language)?;
        Ok(SheetPages {
            sheet: self,
            language,
            position: 0,
        })
    }

    /// Read a declared page by its start ID, not its ordinal or any contained ID.
    pub async fn read_page(
        &self,
        language: Language,
        start_id: u32,
    ) -> Result<SheetPage<'_>, AccessError<S::Error>> {
        self.header.check_language(language)?;
        let pages = self.header.pages();
        let index = pages
            .binary_search_by_key(&start_id, |page| page.start_id)
            .map_err(|_| AccessError::UnknownPage(start_id))?;
        self.load_page(language, pages[index]).await
    }

    /// Read the candidate page for a parent row ID. `None` means the EXH has
    /// no covering range. A covered ID can still be absent from the parsed page.
    /// A declared page that cannot be read is an error.
    pub async fn read_page_for_row(
        &self,
        language: Language,
        id: u32,
    ) -> Result<Option<SheetPage<'_>>, AccessError<S::Error>> {
        self.header.check_language(language)?;
        match self.header.page_for_row(id) {
            Some(page) => self.load_page(language, *page).await.map(Some),
            None => Ok(None),
        }
    }

    /// Visit rows (including subrows) with at most one loaded page at a time.
    /// A visitor error stops the scan; previously visited rows are not rolled back.
    pub async fn visit_rows<E>(
        &self,
        language: Language,
        mut visit: impl FnMut(Row<'_, '_>) -> Result<(), E>,
    ) -> Result<(), E>
    where
        E: From<AccessError<S::Error>>,
    {
        let mut pages = self.pages(language).map_err(AccessError::from)?;
        while let Some(page) = pages.next().await? {
            for row in page.rows() {
                visit(row)?;
            }
        }
        Ok(())
    }

    async fn load_page(
        &self,
        language: Language,
        info: Page,
    ) -> Result<SheetPage<'_>, AccessError<S::Error>> {
        let path = page_path(&self.name, info, language);
        let bytes = read(self.pack, &path).await?;
        let data = Exd::parse(&bytes, &self.header)
            .and_then(|exd| exd.into_page_data(info))
            .map_err(|error| at(path.clone(), error))?;
        Ok(SheetPage {
            path,
            info,
            bytes,
            data,
            header: &self.header,
        })
    }
}

/// An on-demand page cursor. The cursor keeps no previously loaded pages.
pub struct SheetPages<'sheet, S> {
    sheet: &'sheet Sheet<'sheet, S>,
    language: Language,
    position: usize,
}

impl<'sheet, S: PackSource> SheetPages<'sheet, S> {
    /// Read and validate the next EXD page. `None` means all pages were read.
    /// A failed or cancelled read does not advance past the page.
    pub async fn next(&mut self) -> Result<Option<SheetPage<'sheet>>, AccessError<S::Error>> {
        let sheet = self.sheet;
        let Some(info) = sheet.header.pages().get(self.position) else {
            return Ok(None);
        };
        let page = sheet.load_page(self.language, *info).await?;
        self.position += 1;
        Ok(Some(page))
    }
}

/// A validated EXD page that owns its bytes and borrows the sheet header.
pub struct SheetPage<'header> {
    path: String,
    info: Page,
    bytes: Vec<u8>,
    data: PageData,
    header: &'header Exh,
}

impl<'header> SheetPage<'header> {
    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn info(&self) -> Page {
        self.info
    }

    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }

    /// Iterate synchronously in ascending parent ID order and physical subrow order.
    pub fn rows(&self) -> impl Iterator<Item = Row<'_, 'header>> {
        self.data.rows(&self.bytes, self.header)
    }

    /// Borrow the already validated page, without reparsing or copying it.
    pub fn exd(&self) -> Exd<'_, 'header> {
        self.data.view(&self.bytes, self.header)
    }
}

/// Failures from sheet or catalog access, preserving the underlying error.
#[derive(Debug)]
pub enum AccessError<E> {
    Read {
        path: String,
        error: sqpack::Error<E>,
    },
    Decode {
        path: String,
        error: Error,
    },
    Excel(Error),
    UnknownPage(u32),
}

impl<E> From<Error> for AccessError<E> {
    fn from(error: Error) -> Self {
        Self::Excel(error)
    }
}

impl<E: fmt::Display> fmt::Display for AccessError<E> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read { path, error } => write!(f, "{path}: {error}"),
            Self::Decode { path, error } => write!(f, "{path}: {error}"),
            Self::Excel(error) => error.fmt(f),
            Self::UnknownPage(id) => write!(f, "no Excel page starts at row ID {id}"),
        }
    }
}

impl<E: std::error::Error + 'static> std::error::Error for AccessError<E> {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read { error, .. } => Some(error),
            Self::Decode { error, .. } | Self::Excel(error) => Some(error),
            Self::UnknownPage(_) => None,
        }
    }
}

fn at<E>(path: String, error: Error) -> AccessError<E> {
    AccessError::Decode { path, error }
}

async fn read<S: PackSource>(
    pack: &SqPack<S>,
    path: &str,
) -> Result<Vec<u8>, AccessError<S::Error>> {
    pack.read(path).await.map_err(|error| AccessError::Read {
        path: path.to_owned(),
        error,
    })
}

/// The sheet names and IDs in an EXL catalog, in file order.
#[derive(Debug)]
pub struct Catalog {
    pub version: u32,
    entries: Vec<CatalogEntry>,
}

#[derive(Debug, Eq, PartialEq)]
pub struct CatalogEntry {
    /// Original catalog spelling, including any directory or numeric suffix.
    pub name: String,
    /// The catalog ID; `-1` denotes an unassigned ID.
    pub id: i32,
}

impl Catalog {
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.len() > Limits::default().max_input_bytes {
            return Err(Error::BudgetExceeded("EXL input"));
        }
        let text = std::str::from_utf8(bytes).map_err(|_| Error::InvalidData("EXL UTF-8"))?;
        let mut lines = text.strip_prefix('\u{feff}').unwrap_or(text).lines();
        let version = lines
            .next()
            .and_then(|line| line.strip_prefix("EXLT,"))
            .and_then(|version| version.parse().ok())
            .ok_or(Error::InvalidData("EXL header"))?;

        let mut entries = Vec::new();
        let mut seen = BTreeSet::new();
        for line in lines.filter(|line| !line.is_empty()) {
            if entries.len() >= 65_536 {
                return Err(Error::BudgetExceeded("EXL entries"));
            }
            let (name, id) = line
                .split_once(',')
                .ok_or(Error::InvalidData("EXL entry"))?;
            if !valid_sheet_name(name) {
                return Err(Error::InvalidSheetName);
            }
            let id = id.parse().map_err(|_| Error::InvalidData("EXL sheet ID"))?;
            if !seen.insert(name.to_ascii_lowercase()) {
                return Err(Error::InvalidData("duplicate EXL sheet name"));
            }
            entries.push(CatalogEntry {
                name: name.to_owned(),
                id,
            });
        }
        Ok(Self { version, entries })
    }

    pub fn entries(&self) -> &[CatalogEntry] {
        &self.entries
    }
}
