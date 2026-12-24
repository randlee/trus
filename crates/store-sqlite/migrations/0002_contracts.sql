-- Contract rows remain keyed by exact name and version.
CREATE TABLE contract_types (
  name TEXT NOT NULL, version TEXT NOT NULL, state TEXT NOT NULL,
  pin TEXT NOT NULL, definition TEXT NOT NULL, schema_match TEXT NOT NULL,
  lock_id TEXT NOT NULL, released_order TEXT NOT NULL, released_at TEXT NOT NULL,
  PRIMARY KEY(name, version)
);
CREATE TABLE sign_offs (
  name TEXT NOT NULL, version TEXT NOT NULL, stage TEXT NOT NULL, reviewer TEXT NOT NULL,
  outcome TEXT NOT NULL, notes TEXT NOT NULL, at TEXT NOT NULL, evidence_digest TEXT NOT NULL,
  PRIMARY KEY(name, version, stage, reviewer)
);
CREATE TABLE reports (
  name TEXT NOT NULL, version TEXT NOT NULL, repo TEXT NOT NULL, language TEXT NOT NULL,
  suite TEXT NOT NULL, case_id TEXT NOT NULL, data TEXT NOT NULL,
  PRIMARY KEY(name, version, repo, language, suite, case_id)
);
CREATE TABLE history (
  name TEXT NOT NULL, version TEXT NOT NULL, sequence TEXT NOT NULL, data TEXT NOT NULL,
  PRIMARY KEY(name, version, sequence)
);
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
