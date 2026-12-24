text_enum! {
    /// Granular permissions. Keys match the `permissions` table.
    pub enum Permission {
        AdminAccess => "admin.access",
        DashboardRead => "dashboard.read",
        WorksManage => "works.manage",
        WorksPublish => "works.publish",
        TaxonomyManage => "taxonomy.manage",
        ChaptersManage => "chapters.manage",
        MediaUpload => "media.upload",
        UsersRead => "users.read",
        UsersManage => "users.manage",
        RolesManage => "roles.manage",
        AuditRead => "audit.read",
        ContentPurge => "content.purge",
        ShowcaseManage => "showcase.manage",
        ReportsManage => "reports.manage",
        CommentsModerate => "comments.moderate",
        DeliveriesManage => "deliveries.manage",
        BillingManage => "billing.manage",
        SourcesManage => "sources.manage",
        AdsManage => "ads.manage",
        StatsView => "stats.view",
        SecurityManage => "security.manage",
        CopyrightManage => "copyright.manage",
        PagesManage => "pages.manage",
        GroupsManage => "groups.manage",
    }
}

/// Role assigned to every new account.
pub const DEFAULT_ROLE: &str = "reader";
/// Role that cannot lose its last member (prevents lock-out).
pub const ADMIN_ROLE: &str = "admin";
