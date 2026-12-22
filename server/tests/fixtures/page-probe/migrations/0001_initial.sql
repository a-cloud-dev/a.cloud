CREATE TABLE "note" (
    "tenant" text NOT NULL,
    "id" bigint GENERATED ALWAYS AS IDENTITY,
    "title" text NOT NULL,
    "picture" text,
    PRIMARY KEY ("tenant", "id")
);
