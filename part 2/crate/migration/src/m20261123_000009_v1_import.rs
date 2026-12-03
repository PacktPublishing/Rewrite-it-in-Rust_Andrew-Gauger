//! What V2 needs to hold V1's ten years (Chapter 15).
//!
//! V1's 9,054 manufacturer calls were sent without a correlation ID, so
//! one is not invented for them: an imported call keeps V1's request ID
//! instead, and every row has exactly one of the two.
//!
//! The import writes one summary row per table to the audit log, not one
//! per row. That row is an `IMPORT`, and it names no single row.

use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, m: &SchemaManager) -> Result<(), DbErr> {
        m.get_connection()
            .execute_unprepared(
                r#"
ALTER TABLE manufacturer_orders
    ALTER COLUMN correlation_id DROP NOT NULL,
    ADD COLUMN v1_request_id integer UNIQUE,
    ADD CONSTRAINT manufacturer_orders_one_origin
        CHECK ((correlation_id IS NULL) <> (v1_request_id IS NULL));

ALTER TABLE audit_log
    DROP CONSTRAINT audit_log_action_check,
    ADD CONSTRAINT audit_log_action_check
        CHECK (action IN ('INSERT', 'UPDATE', 'DELETE', 'IMPORT')),
    ALTER COLUMN row_id DROP NOT NULL,
    ADD CONSTRAINT audit_log_import_has_no_row
        CHECK ((action = 'IMPORT') = (row_id IS NULL));
"#,
            )
            .await?;
        Ok(())
    }

    async fn down(&self, m: &SchemaManager) -> Result<(), DbErr> {
        // Fails, and leaves the schema as it is, while imported rows
        // remain: rolling back the import is a restore, not a migration.
        m.get_connection()
            .execute_unprepared(
                r#"
ALTER TABLE audit_log
    DROP CONSTRAINT audit_log_import_has_no_row,
    ALTER COLUMN row_id SET NOT NULL,
    DROP CONSTRAINT audit_log_action_check,
    ADD CONSTRAINT audit_log_action_check
        CHECK (action IN ('INSERT', 'UPDATE', 'DELETE'));

ALTER TABLE manufacturer_orders
    DROP CONSTRAINT manufacturer_orders_one_origin,
    DROP COLUMN v1_request_id,
    ALTER COLUMN correlation_id SET NOT NULL;
"#,
            )
            .await?;
        Ok(())
    }
}
