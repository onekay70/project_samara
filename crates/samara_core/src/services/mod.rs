pub mod address;
pub mod audit;
pub mod captcha;
pub mod csv;
pub mod dual_control;
pub mod letterhead;
pub mod mailer;
pub mod metrics;
pub mod module_presets;
pub mod module_registry;
pub mod modules;
pub mod notifications;
pub mod oidc;
pub mod password_gen;
pub mod rbac;
pub mod retention;
pub mod session_store;
pub mod totp;
pub mod uploads;
pub mod users;
pub mod validation;
pub mod visitor;

pub use audit::log_audit;
pub use captcha as captcha_svc; // ← alias module
pub use mailer::{MailJob, Mailer};
pub use password_gen::{generate_password, password_meets_policy, strength_score};
pub use rbac::{build_menu_tree, get_user_roles, roles_grant, validate_roles};
pub use users::fetch_user_view;
