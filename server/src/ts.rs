use std::path::Path;

use acloud_api::{
    AdminUser, AgentAppChoice, AgentAppInput, AgentAppOption, AgentCallView, AgentFolderOption,
    AgentTokenView, ApiError, AppPasswordTarget, AppTokenView, ChangePasswordRequest,
    CreateAgentTokenRequest, CreateAppTokenRequest, CreateFolderRequest, CreateGroupRequest,
    CreateShareRequest, CreateTeamFolderRequest, CreateUserRequest, CreatedAgentToken,
    CreatedAppToken, Crumb, DeleteUserRequest, DeletedAccountView, DeletionMode, DeletionPlanView,
    EntryPage, FileActivity, FileComment, FileEntry, FileList, FileVersion, FilesHome, FolderView,
    GroupView, LoginFlowView, LoginRequest, Me, NewFileComment, NewShareGrantee, PasswordUpdate,
    Person, PublicPasswordRequest, PublicShare, RelocateRequest, ResetPasswordRequest, Role,
    SetMembersRequest, SetTeamGroupRequest, SetupRequest, SetupState, ShareGrantee, ShareTargets,
    ShareView, StarRequest, SystemStats, TeamFolderView, TeamGroupView, TeamRole,
    UpdateShareRequest, UpdateTeamFolderRequest, UpdateUserRequest, Usage,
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
    AppPasswordTarget::export_all(&config)?;
    AppTokenView::export_all(&config)?;
    CreateAppTokenRequest::export_all(&config)?;
    CreatedAppToken::export_all(&config)?;
    LoginFlowView::export_all(&config)?;
    SystemStats::export_all(&config)?;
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
    export_agent_types(&config)?;
    export_service_types(&config)
}

fn export_agent_types(config: &Config) -> Result<(), ExportError> {
    AgentAppChoice::export_all(config)?;
    AgentAppInput::export_all(config)?;
    AgentAppOption::export_all(config)?;
    AgentFolderOption::export_all(config)?;
    AgentTokenView::export_all(config)?;
    AgentCallView::export_all(config)?;
    CreateAgentTokenRequest::export_all(config)?;
    CreatedAgentToken::export_all(config)?;

    Ok(())
}

fn export_service_types(config: &Config) -> Result<(), ExportError> {
    acloud_api::export_identity_types(config)?;
    acloud_api::export_iam_types(config)?;
    acloud_api::export_instance_types(config)?;
    acloud_api::export_health_types(config)?;
    acloud_api::export_security_types(config)?;
    acloud_api::export_start_types(config)?;
    acloud_api::export_preference_types(config)?;
    acloud_api::export_notification_types(config)?;
    acloud_api::export_search_types(config)?;
    acloud_api::export_mail_types(config)?;
    acloud_api::export_call_types(config)?;
    acloud_api::export_mail_view_types(config)?;
    acloud_api::export_admin_user_types(config)?;
    acloud_api::export_ai_types(config)?;
    acloud_api::export_access_types(config)?;
    acloud_api::export_plugin_types(config)?;
    acloud_api::export_live_types(config)?;
    acloud_api::export_opening_types(config)?;
    acloud_api::export_component_types(config)?;
    acloud_api::export_store_types(config)?;

    Ok(())
}
