CREATE TABLE "letter" (
    "tenant" text NOT NULL,
    "id" bigint GENERATED ALWAYS AS IDENTITY,
    "subject" text NOT NULL,
    "recipient" text NOT NULL,
    "text" text NOT NULL,
    "copy" text,
    "copy_name" text,
    "node" text,
    PRIMARY KEY ("tenant", "id")
);
