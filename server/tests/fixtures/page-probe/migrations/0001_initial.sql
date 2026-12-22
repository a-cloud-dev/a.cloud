CREATE TABLE "note" (
    "tenant" text NOT NULL,
    "id" bigint GENERATED ALWAYS AS IDENTITY,
    "title" text NOT NULL,
    PRIMARY KEY ("tenant", "id")
);
