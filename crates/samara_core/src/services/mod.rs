pub mod address;
pub mod audit;
pub mod captcha;
pub mod csv;
pub mod mailer;
pub mod modules;
pub mod password_gen;
pub mod visitor;
pub mod rbac;
pub mod session_store;
pub mod users;
pub mod validation;

pub use audit::log_audit;
pub use captcha as captcha_svc;          // ← alias module
pub use mailer::{MailJob, Mailer};
pub use password_gen::{generate_password, strength_score};
pub use rbac::{build_menu_tree, get_user_roles, roles_grant, validate_roles};
pub use users::fetch_user_view;
