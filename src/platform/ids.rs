use uuid::Uuid;

pub fn generate_uid(prefix: &str) -> String {
    format!("{prefix}_{}", Uuid::new_v4().simple())
}
