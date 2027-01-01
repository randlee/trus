CREATE TABLE discussion (
  name TEXT NOT NULL, version TEXT NOT NULL, sequence TEXT NOT NULL, data TEXT NOT NULL,
  PRIMARY KEY(name, version, sequence)
) WITHOUT ROWID;
CREATE TRIGGER discussion_insert BEFORE INSERT ON discussion
WHEN EXISTS (SELECT 1 FROM discussion WHERE name=NEW.name AND version=NEW.version AND sequence=NEW.sequence)
BEGIN SELECT RAISE(ABORT, 'discussion entry already exists'); END;
CREATE TRIGGER discussion_update BEFORE UPDATE ON discussion
BEGIN SELECT RAISE(ABORT, 'discussion is append-only'); END;
CREATE TRIGGER discussion_delete BEFORE DELETE ON discussion
BEGIN SELECT RAISE(ABORT, 'discussion is append-only'); END;
