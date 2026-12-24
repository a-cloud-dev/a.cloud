CREATE TABLE "note" (
    "tenant" text NOT NULL,
    "id" bigint GENERATED ALWAYS AS IDENTITY,
    "owner" text NOT NULL,
    "name" text NOT NULL,
    "body" text NOT NULL,
    PRIMARY KEY ("tenant", "id")
);
