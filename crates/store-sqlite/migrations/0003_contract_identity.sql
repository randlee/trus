-- Preserve deployed rows while removing SQLite alternate row identities.
DROP TRIGGER released_type_insert;
DROP TRIGGER released_type_update;
DROP TRIGGER released_type_delete;
DROP TRIGGER released_sign_offs_insert;
DROP TRIGGER released_sign_offs_update;
DROP TRIGGER released_sign_offs_delete;
DROP TRIGGER released_reports_insert;
DROP TRIGGER released_reports_update;
DROP TRIGGER released_reports_delete;
DROP TRIGGER released_history_insert;
DROP TRIGGER released_history_update;
DROP TRIGGER released_history_delete;
ALTER TABLE contract_types RENAME TO old_contract_types;
ALTER TABLE sign_offs RENAME TO old_sign_offs;
ALTER TABLE reports RENAME TO old_reports;
ALTER TABLE history RENAME TO old_history;
CREATE TABLE contract_types (
  name TEXT NOT NULL, version TEXT NOT NULL, state TEXT NOT NULL,
  pin TEXT NOT NULL, definition TEXT NOT NULL, schema_match TEXT NOT NULL,
  lock_id TEXT NOT NULL, released_order TEXT NOT NULL, released_at TEXT NOT NULL,
  PRIMARY KEY(name, version)
) WITHOUT ROWID;
CREATE TABLE sign_offs (
  name TEXT NOT NULL, version TEXT NOT NULL, stage TEXT NOT NULL, reviewer TEXT NOT NULL,
  outcome TEXT NOT NULL, notes TEXT NOT NULL, at TEXT NOT NULL, evidence_digest TEXT NOT NULL,
  PRIMARY KEY(name, version, stage, reviewer)
) WITHOUT ROWID;
CREATE TABLE reports (
  name TEXT NOT NULL, version TEXT NOT NULL, repo TEXT NOT NULL, language TEXT NOT NULL,
  suite TEXT NOT NULL, case_id TEXT NOT NULL, data TEXT NOT NULL,
  PRIMARY KEY(name, version, repo, language, suite, case_id)
) WITHOUT ROWID;
CREATE TABLE history (
  name TEXT NOT NULL, version TEXT NOT NULL, sequence TEXT NOT NULL, data TEXT NOT NULL,
  PRIMARY KEY(name, version, sequence)
) WITHOUT ROWID;
INSERT INTO contract_types SELECT * FROM old_contract_types;
INSERT INTO sign_offs SELECT * FROM old_sign_offs;
INSERT INTO reports SELECT * FROM old_reports;
INSERT INTO history SELECT * FROM old_history;
DROP TABLE old_contract_types;
DROP TABLE old_sign_offs;
DROP TABLE old_reports;
DROP TABLE old_history;
CREATE TRIGGER released_type_insert BEFORE INSERT ON contract_types
WHEN EXISTS (SELECT 1 FROM contract_types WHERE name=NEW.name AND version=NEW.version AND state='released')
BEGIN SELECT RAISE(ABORT, 'released type'); END;
CREATE TRIGGER released_type_update BEFORE UPDATE ON contract_types
WHEN OLD.state='released' OR EXISTS (SELECT 1 FROM contract_types WHERE name=NEW.name AND version=NEW.version AND state='released')
BEGIN SELECT RAISE(ABORT, 'released type'); END;
CREATE TRIGGER released_type_delete BEFORE DELETE ON contract_types WHEN OLD.state='released'
BEGIN SELECT RAISE(ABORT, 'released type'); END;
CREATE TRIGGER released_sign_offs_insert BEFORE INSERT ON sign_offs
WHEN EXISTS (SELECT 1 FROM contract_types WHERE name=NEW.name AND version=NEW.version AND state='released')
BEGIN SELECT RAISE(ABORT, 'released child'); END;
CREATE TRIGGER released_sign_offs_update BEFORE UPDATE ON sign_offs
WHEN EXISTS (SELECT 1 FROM contract_types WHERE name=OLD.name AND version=OLD.version AND state='released') OR EXISTS (SELECT 1 FROM contract_types WHERE name=NEW.name AND version=NEW.version AND state='released')
BEGIN SELECT RAISE(ABORT, 'released child'); END;
CREATE TRIGGER released_sign_offs_delete BEFORE DELETE ON sign_offs
WHEN EXISTS (SELECT 1 FROM contract_types WHERE name=OLD.name AND version=OLD.version AND state='released')
BEGIN SELECT RAISE(ABORT, 'released child'); END;
CREATE TRIGGER released_reports_insert BEFORE INSERT ON reports
WHEN EXISTS (SELECT 1 FROM contract_types WHERE name=NEW.name AND version=NEW.version AND state='released')
BEGIN SELECT RAISE(ABORT, 'released child'); END;
CREATE TRIGGER released_reports_update BEFORE UPDATE ON reports
WHEN EXISTS (SELECT 1 FROM contract_types WHERE name=OLD.name AND version=OLD.version AND state='released') OR EXISTS (SELECT 1 FROM contract_types WHERE name=NEW.name AND version=NEW.version AND state='released')
BEGIN SELECT RAISE(ABORT, 'released child'); END;
CREATE TRIGGER released_reports_delete BEFORE DELETE ON reports
WHEN EXISTS (SELECT 1 FROM contract_types WHERE name=OLD.name AND version=OLD.version AND state='released')
BEGIN SELECT RAISE(ABORT, 'released child'); END;
CREATE TRIGGER released_history_insert BEFORE INSERT ON history
WHEN EXISTS (SELECT 1 FROM contract_types WHERE name=NEW.name AND version=NEW.version AND state='released')
BEGIN SELECT RAISE(ABORT, 'released child'); END;
CREATE TRIGGER released_history_update BEFORE UPDATE ON history
WHEN EXISTS (SELECT 1 FROM contract_types WHERE name=OLD.name AND version=OLD.version AND state='released') OR EXISTS (SELECT 1 FROM contract_types WHERE name=NEW.name AND version=NEW.version AND state='released')
BEGIN SELECT RAISE(ABORT, 'released child'); END;
CREATE TRIGGER released_history_delete BEFORE DELETE ON history
WHEN EXISTS (SELECT 1 FROM contract_types WHERE name=OLD.name AND version=OLD.version AND state='released')
BEGIN SELECT RAISE(ABORT, 'released child'); END;
