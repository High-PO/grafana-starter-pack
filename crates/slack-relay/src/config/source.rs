//! Where configuration comes from. The process environment in production, a map in tests.

#[cfg(test)]
use std::collections::BTreeMap;

pub(crate) trait EnvSource {
    /// The value of a variable. `Err(())` when it exists but is not valid UTF-8.
    fn get(&self, name: &str) -> Result<Option<String>, ()>;
    /// Names of all variables (non-UTF-8 names are reported as `None`).
    fn names(&self) -> Vec<Option<String>>;
    /// Contents of a secret file (bounded by the caller).
    fn read_file(&self, path: &str, limit: u64) -> std::io::Result<Vec<u8>>;
}

#[derive(Debug, Default)]
pub(crate) struct ProcessEnv;

impl EnvSource for ProcessEnv {
    fn get(&self, name: &str) -> Result<Option<String>, ()> {
        match std::env::var(name) {
            Ok(v) => Ok(Some(v)),
            Err(std::env::VarError::NotPresent) => Ok(None),
            Err(std::env::VarError::NotUnicode(_)) => Err(()),
        }
    }

    fn names(&self) -> Vec<Option<String>> {
        std::env::vars_os().map(|(k, _)| k.into_string().ok()).collect()
    }

    fn read_file(&self, path: &str, limit: u64) -> std::io::Result<Vec<u8>> {
        use std::io::Read;
        let file = std::fs::File::open(path)?;
        let mut buf = Vec::new();
        let _read = file.take(limit.saturating_add(1)).read_to_end(&mut buf)?;
        Ok(buf)
    }
}

/// In-memory source for tests.
#[cfg(test)]
#[derive(Debug, Default, Clone)]
pub(crate) struct MapEnv {
    pub(crate) vars: BTreeMap<String, String>,
    pub(crate) files: BTreeMap<String, Vec<u8>>,
}

#[cfg(test)]
impl EnvSource for MapEnv {
    fn get(&self, name: &str) -> Result<Option<String>, ()> {
        Ok(self.vars.get(name).cloned())
    }

    fn names(&self) -> Vec<Option<String>> {
        self.vars.keys().cloned().map(Some).collect()
    }

    fn read_file(&self, path: &str, _limit: u64) -> std::io::Result<Vec<u8>> {
        self.files
            .get(path)
            .cloned()
            .ok_or_else(|| std::io::Error::from(std::io::ErrorKind::NotFound))
    }
}
