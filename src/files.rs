use cabynotes::document::Document;
use gio::prelude::*;
use std::{io::Read, path::PathBuf};

pub const MAX_FILE_BYTES: usize = 64 * 1024 * 1024;
pub const TOO_LARGE: &str = "This file exceeds the 64 MiB limit.";

pub struct SavedFile {
    file: gio::File,
    etag: Option<glib::GString>,
}

impl SavedFile {
    pub fn name(&self) -> Option<String> {
        self.file
            .basename()
            .map(|path| path.to_string_lossy().into_owned())
    }

    pub fn directory(&self) -> Option<PathBuf> {
        self.file.parent()?.path()
    }

    pub fn load(file: &gio::File) -> Result<(Document, Self), String> {
        let kind = file.query_file_type(gio::FileQueryInfoFlags::NONE, gio::Cancellable::NONE);
        if !matches!(kind, gio::FileType::Regular | gio::FileType::Unknown) {
            return Err("Choose a regular text file.".into());
        }
        let stream = file
            .read(gio::Cancellable::NONE)
            .map_err(|error| error.to_string())?;
        let info = stream
            .query_info("etag::value,standard::size", gio::Cancellable::NONE)
            .map_err(|error| error.to_string())?;
        if info.size() > MAX_FILE_BYTES as i64 {
            return Err(TOO_LARGE.into());
        }
        let mut bytes = Vec::new();
        stream
            .into_read()
            .take(MAX_FILE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| error.to_string())?;
        if bytes.len() > MAX_FILE_BYTES {
            return Err(TOO_LARGE.into());
        }
        let etag = info.etag();
        let document = Document::decode(&bytes)?;
        Ok((
            document,
            Self {
                file: file.clone(),
                etag,
            },
        ))
    }

    pub fn save(
        previous: Option<&Self>,
        destination: Option<gio::File>,
        document: &Document,
    ) -> Result<Self, String> {
        let file = destination
            .or_else(|| previous.map(|saved| saved.file.clone()))
            .ok_or("Choose a destination first.")?;
        let etag = previous
            .filter(|saved| saved.file.equal(&file))
            .and_then(|saved| saved.etag.as_deref());
        let bytes = Document::encode(&document.text, document.format);
        if bytes.len() > MAX_FILE_BYTES {
            return Err(TOO_LARGE.into());
        }
        match file.replace_contents(
            &bytes,
            etag,
            false,
            gio::FileCreateFlags::NONE,
            gio::Cancellable::NONE,
        ) {
            Ok(etag) => Ok(Self { file, etag }),
            Err(error) if error.matches(gio::IOErrorEnum::WrongEtag) => Err(
                "This file changed on disk. Use Save As to save your edits to another file.".into(),
            ),
            Err(error) => Err(error.to_string()),
        }
    }
}
