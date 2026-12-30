CREATE TABLE "event" (
    "tenant" text NOT NULL,
    "id" bigint GENERATED ALWAYS AS IDENTITY,
    "title" text NOT NULL,
    "text" text NOT NULL,
    "day" text NOT NULL,
    "people" text NOT NULL,
    "about" text NOT NULL,
    "about_to" text NOT NULL,
    "file" text,
    PRIMARY KEY ("tenant", "id")
);
