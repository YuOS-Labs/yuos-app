use std::{fmt, sync::Arc};

use crate::{AppId, AppInfo, backend::BackendName, fl};

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub enum OperationKind {
    Install,
    /// Only for a `.run` installer.
    InstallAsAdmin,
    Uninstall { purge_data: bool },
    Update,
    RepositoryAdd(Vec<RepositoryAdd>),
    RepositoryRemove(Vec<RepositoryRemove>, bool),
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct Operation {
    pub kind: OperationKind,
    pub backend_name: BackendName,
    pub package_ids: Vec<AppId>,
    pub infos: Vec<Arc<AppInfo>>,
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct RepositoryAdd {
    pub id: String,
    pub data: Vec<u8>,
}

impl RepositoryAdd {
    fn ids(adds: &[Self]) -> String {
        adds.iter()
            .map(|x| x.id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub struct RepositoryRemove {
    pub id: String,
    pub name: String,
}

impl RepositoryRemove {
    fn ids(rms: &[Self]) -> String {
        rms.iter()
            .map(|x| x.id.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RepositoryRemoveError {
    pub rms: Vec<RepositoryRemove>,
    pub installed: Vec<(String, String)>,
}

impl fmt::Display for RepositoryRemoveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "failed to remove repositories {} as it still has {} installed {}",
            RepositoryRemove::ids(&self.rms),
            self.installed.len(),
            if self.installed.len() == 1 {
                "item"
            } else {
                "items"
            }
        )
    }
}

impl std::error::Error for RepositoryRemoveError {}

impl Operation {
    /// Yu Apps are delivered by Yu OS rather than a package backend.
    pub fn is_yuos_app(&self) -> bool {
        self.infos
            .iter()
            .any(|info| info.source_id == crate::yuos_apps::SOURCE_ID)
    }

    pub fn pending_text(&self, progress: i32) -> String {
        let (name, source) = self.app();
        match &self.kind {
            OperationKind::Install | OperationKind::InstallAsAdmin => fl!(
                "operation-installing",
                name = name,
                source = source,
                percent = progress
            ),
            OperationKind::Uninstall { .. } => fl!(
                "operation-uninstalling",
                name = name,
                source = source,
                percent = progress
            ),
            OperationKind::Update => fl!(
                "operation-updating",
                name = name,
                source = source,
                percent = progress
            ),
            OperationKind::RepositoryAdd(adds) => fl!(
                "operation-adding-repositories",
                names = RepositoryAdd::ids(adds),
                percent = progress
            ),
            OperationKind::RepositoryRemove(rms, _force) => fl!(
                "operation-removing-repositories",
                names = RepositoryRemove::ids(rms),
                percent = progress
            ),
        }
    }

    pub fn failed_dialog(&self, err: &str) -> (String, String) {
        let (name, source) = self.app();
        let title = match &self.kind {
            OperationKind::Install | OperationKind::InstallAsAdmin => {
                fl!("install-failed", name = name, source = source)
            }
            OperationKind::Uninstall { .. } => {
                fl!("uninstall-failed", name = name, source = source)
            }
            OperationKind::Update => fl!("update-failed", name = name, source = source),
            OperationKind::RepositoryAdd(_) => fl!("add-repositories-failed"),
            OperationKind::RepositoryRemove(..) => fl!("remove-repositories-failed"),
        };
        let subject = match &self.kind {
            OperationKind::RepositoryAdd(adds) => RepositoryAdd::ids(adds),
            OperationKind::RepositoryRemove(rms, _force) => RepositoryRemove::ids(rms),
            _ => format!(
                "{} ({})",
                self.package_ids[0].raw(),
                self.infos[0].source_id
            ),
        };
        (title, format!("{subject}\n{err}"))
    }

    /// Name and source of the first App. Repository operations have none.
    //TODO: get ids and names from all packages
    fn app(&self) -> (&str, &str) {
        self.infos.first().map_or(("", ""), |info| {
            (info.name.as_str(), info.source_name.as_str())
        })
    }
}
