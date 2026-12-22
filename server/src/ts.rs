use std::path::Path;

use acloud_api::{
    AdminUser, AgentCallView, AgentFolderOption, AgentTokenView, ApiError, AppTokenView,
    ChangePasswordRequest, CreateAgentTokenRequest, CreateAppTokenRequest, CreateFolderRequest,
    CreateGroupRequest, CreateShareRequest, CreateTeamFolderRequest, CreateUserRequest,
    CreatedAgentToken, CreatedAppToken, Crumb, DeleteUserRequest, DeletedAccountView, DeletionMode,
    DeletionPlanView, EntryPage, FileActivity, FileComment, FileEntry, FileList, FileVersion,
    FilesHome, FolderView, GroupView, LoginFlowView, LoginRequest, Me, NewFileComment,
    NewShareGrantee, PasswordUpdate, Person, PublicPasswordRequest, PublicShare, RelocateRequest,
    ResetPasswordRequest, Role, SetMembersRequest, SetTeamGroupRequest, SetupRequest, SetupState,
    ShareGrantee, ShareTargets, ShareView, StarRequest, SystemStats, TeamFolderView, TeamGroupView,
    TeamRole, UpdateShareRequest, UpdateTeamFolderRequest, UpdateUserRequest, Usage,
};
use ts_rs::{Config, ExportError, TS};

pub const GENERATED_FILE: &str = "api.ts";

pub fn export_api_types(directory: &Path) -> Result<(), ExportError> {
    let config = Config::new().with_out_dir(directory);
    Me::export_all(&config)?;
    Usage::export_all(&config)?;
    SetupState::export_all(&config)?;
    SetupRequest::export_all(&config)?;
    LoginRequest::export_all(&config)?;
    Person::export_all(&config)?;
    Role::export_all(&config)?;
    FileEntry::export_all(&config)?;
    FilesHome::export_all(&config)?;
    Crumb::export_all(&config)?;
    FolderView::export_all(&config)?;
    EntryPage::export_all(&config)?;
    FileComment::export_all(&config)?;
    FileActivity::export_all(&config)?;
    NewFileComment::export_all(&config)?;
    FileList::export_all(&config)?;
    CreateFolderRequest::export_all(&config)?;
    RelocateRequest::export_all(&config)?;
    StarRequest::export_all(&config)?;
    FileVersion::export_all(&config)?;
    ShareGrantee::export_all(&config)?;
    ShareView::export_all(&config)?;
    NewShareGrantee::export_all(&config)?;
    CreateShareRequest::export_all(&config)?;
    PasswordUpdate::export_all(&config)?;
    UpdateShareRequest::export_all(&config)?;
    ShareTargets::export_all(&config)?;
    PublicShare::export_all(&config)?;
    PublicPasswordRequest::export_all(&config)?;
    GroupView::export_all(&config)?;
    CreateGroupRequest::export_all(&config)?;
    SetMembersRequest::export_all(&config)?;
    AdminUser::export_all(&config)?;
    CreateUserRequest::export_all(&config)?;
    UpdateUserRequest::export_all(&config)?;
    ResetPasswordRequest::export_all(&config)?;
    ChangePasswordRequest::export_all(&config)?;
    AppTokenView::export_all(&config)?;
    CreateAppTokenRequest::export_all(&config)?;
    CreatedAppToken::export_all(&config)?;
    LoginFlowView::export_all(&config)?;
    SystemStats::export_all(&config)?;
    AgentFolderOption::export_all(&config)?;
    AgentTokenView::export_all(&config)?;
    AgentCallView::export_all(&config)?;
    CreateAgentTokenRequest::export_all(&config)?;
    CreatedAgentToken::export_all(&config)?;
    DeletionPlanView::export_all(&config)?;
    DeletionMode::export_all(&config)?;
    DeleteUserRequest::export_all(&config)?;
    DeletedAccountView::export_all(&config)?;
    TeamRole::export_all(&config)?;
    TeamGroupView::export_all(&config)?;
    TeamFolderView::export_all(&config)?;
    CreateTeamFolderRequest::export_all(&config)?;
    UpdateTeamFolderRequest::export_all(&config)?;
    SetTeamGroupRequest::export_all(&config)?;
    ApiError::export_all(&config)?;
    export_service_types(&config)
}

fn export_service_types(config: &Config) -> Result<(), ExportError> {
    acloud_api::export_office_types(config)?;
    acloud_api::export_editing_types(config)?;
    acloud_api::export_identity_types(config)?;
    acloud_api::export_iam_types(config)?;
    acloud_api::export_instance_types(config)?;
    acloud_api::export_health_types(config)?;
    acloud_api::export_security_types(config)?;
    acloud_api::export_start_types(config)?;
    acloud_api::export_dav_types(config)?;
    acloud_api::export_calls_types(config)?;
    acloud_api::export_chat_types(config)?;
    acloud_api::export_wiki_types(config)?;
    acloud_api::export_mail_types(config)?;
    acloud_api::export_admin_user_types(config)?;
    acloud_api::export_ai_types(config)?;
    acloud_api::export_access_types(config)?;
    acloud_api::export_plugin_types(config)?;
    acloud_api::export_component_types(config)?;
    acloud_api::export_store_types(config)?;
    export_tex_types(config)?;

    Ok(())
}

fn export_tex_types(config: &Config) -> Result<(), ExportError> {
    acloud_api::CreateTexProjectRequest::export_all(config)?;
    acloud_api::CreateTexProjectResponse::export_all(config)?;
    acloud_api::TexProjectView::export_all(config)?;
    acloud_api::TexEngine::export_all(config)?;
    acloud_api::TexCompileFile::export_all(config)?;
    acloud_api::TexCompileRequest::export_all(config)?;
    acloud_api::TexCompileResponse::export_all(config)?;
    acloud_api::AddTexProjectFileRequest::export_all(config)?;
    acloud_api::RenameTexProjectFileRequest::export_all(config)?;
    acloud_api::DeleteTexProjectFileRequest::export_all(config)?;
    acloud_api::TexPresenceRequest::export_all(config)?;
    acloud_api::TexPresenceResponse::export_all(config)?;

    Ok(())
}
