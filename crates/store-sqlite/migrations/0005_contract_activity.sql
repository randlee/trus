-- Global contract activity, ordered by its database-assigned sequence.
CREATE TABLE contract_activity (
  sequence INTEGER PRIMARY KEY AUTOINCREMENT,
  data TEXT NOT NULL
);
CREATE TRIGGER contract_activity_update BEFORE UPDATE ON contract_activity
BEGIN SELECT RAISE(ABORT, 'contract activity is append-only'); END;
CREATE TRIGGER contract_activity_delete BEFORE DELETE ON contract_activity
BEGIN SELECT RAISE(ABORT, 'contract activity is append-only'); END;
CREATE TRIGGER contract_activity_insert BEFORE INSERT ON contract_activity
WHEN EXISTS (SELECT 1 FROM contract_activity WHERE sequence = NEW.sequence)
BEGIN SELECT RAISE(ABORT, 'contract activity already exists'); END;
