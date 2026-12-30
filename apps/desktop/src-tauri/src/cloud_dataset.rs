#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub(crate) struct DatasetRoot {
    pub folder_id: String,
    pub name: String,
    pub dataset_id: String,
    pub modified_time: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DatasetDiscovery {
    Selected { root: DatasetRoot, created: bool },
    Choose(Vec<DatasetRoot>),
}
