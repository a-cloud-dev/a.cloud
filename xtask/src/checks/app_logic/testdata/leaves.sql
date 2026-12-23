-- mail leaves; it is gone
DROP TABLE mail_messages CASCADE;
DELETE FROM users WHERE id IN (SELECT id FROM dav_inbox WHERE 'a;b' = 'c');
REVOKE ALL ON mail_messages FROM acloud;
ALTER TABLE mail_messages SET SCHEMA mail;
ALTER TABLE mail.mail_messages OWNER TO mail;
