---
description: Decide who may do what, in every app, and find out why somebody can or cannot open something.
---
# Permissions

You find all of this in **Admin**.

## Create many people at once

Under **Users**, **Import people from a file** takes a CSV file with one person per line. The first line names the columns: `username` (required), `displayName`, `email`, `title` (job title), `department`, `password`, `groups` and `quotaGB`. Job title and department appear in the pages of a.cloud only while an app that needs them, such as an org chart, is installed. The result you can download uses the same names.

## Bring people together in groups

Under **Groups** you put together who works together. Files and calendars can then be shared with the group. Whoever joins sees them, whoever leaves no longer does.

## Set a rule for everybody

People share what is theirs by themselves. A rule stands above that. Under **Permissions**, press **New rule** and say:

- what it is about, for example **Create public links**
- if it allows or denies it
- for whom, where, and when it holds

The window repeats the rule in one sentence before you save it.

## What counts in the end

1. Whoever has no part in a thing does not see it. No rule changes that.
2. The role somebody has on it allows some actions, such as reading or changing.
3. A rule that allows can add an action.
4. A rule that denies always wins.

## Apps that read all files of a kind

An app can ask a person to read all their files of a kind, for example all files named as PDF. The administrator can switch this off for everybody, and each person takes it back under **Files in apps**. a.cloud cannot check that an app deletes what it has read.

An agent never reads by this consent, neither directly nor through work it has caused. Giving the consent takes the app out of the person's agent keys. What the app has stored reaches an agent only if the person puts the app into a key again, and the key page then says so. The mark follows jobs, not data: a tool can leave a note in the app's own tables which a scheduled job reads later with the consent, and a.cloud does not see that. Nor does the mark come with files: a file an agent changes raises an ordinary event, and what the app does on hearing it may read with the consent. An app that may read by consent is trusted with this.

## Find out why

**Explain access** answers three questions with the same check the apps use: can this person do this, who can access this, and what can this person do. It shows every step that led to the answer.

## See what happened

**Audit** lists sign-ins, security changes, shares and what administrators did. You can filter it and take it out as a CSV file.
