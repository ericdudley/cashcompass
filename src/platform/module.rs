use std::sync::Arc;

use crate::platform::db::Database;
use crate::platform::error::AppError;

pub type ResetHook = Arc<dyn Fn(&Database) -> Result<(), AppError> + Send + Sync>;

#[derive(Clone, Debug)]
pub struct NavItem {
    pub id: &'static str,
    pub label: &'static str,
    pub href: &'static str,
}

#[derive(Clone, Debug)]
pub struct ModuleDescriptor {
    pub id: &'static str,
    pub name: &'static str,
    pub description: &'static str,
    pub base_path: &'static str,
    pub entry_path: &'static str,
    pub nav_items: Vec<NavItem>,
    pub styles: Vec<&'static str>,
    pub scripts: Vec<&'static str>,
    pub badge: &'static str,
}

#[derive(Clone)]
pub struct ModuleRegistry {
    pub hub_name: String,
    modules: Vec<ModuleDescriptor>,
    reset_hooks: Vec<ResetHook>,
}

impl ModuleRegistry {
    pub fn new(hub_name: impl Into<String>) -> Self {
        Self {
            hub_name: hub_name.into(),
            modules: Vec::new(),
            reset_hooks: Vec::new(),
        }
    }

    pub fn add(&mut self, module: ModuleDescriptor) {
        self.modules.push(module);
    }

    pub fn add_reset_hook<F>(&mut self, hook: F)
    where
        F: Fn(&Database) -> Result<(), AppError> + Send + Sync + 'static,
    {
        self.reset_hooks.push(Arc::new(hook));
    }

    pub fn modules(&self) -> &[ModuleDescriptor] {
        &self.modules
    }

    pub fn get(&self, module_id: &str) -> Option<&ModuleDescriptor> {
        self.modules.iter().find(|m| m.id == module_id)
    }

    pub fn static_url(&self, module: &ModuleDescriptor, filename: &str) -> String {
        format!("/static/modules/{}/{filename}", module.id)
    }

    pub async fn reset_all(&self, db: &Database) -> Result<(), AppError> {
        let hooks = self.reset_hooks.clone();
        let db = db.clone();
        tokio::task::spawn_blocking(move || {
            for hook in &hooks {
                hook(&db)?;
            }
            Ok::<(), AppError>(())
        })
        .await
        .map_err(|e| AppError::Internal(format!("reset task failed: {e}")))?
    }
}
