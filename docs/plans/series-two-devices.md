# Series changed on two devices (A7–A9)

Plan of 2026-12-24, built on 2026-12-25 (`core/src/doc/family.rs`). Numbers as in
[../testing/findings.md](../testing/findings.md).

## How it worked before

"Change the rule from this date on" (`core/src/doc/repeat.rs`) splits a series in two:

- the old record gets an end, the day before;
- a new record `<id>.<date>` gets a **copy** of title, color, description and reminder;
- ticks, cancels and changes of later dates are **moved** to the new id.

Copying and moving only cover what this device knows at that moment. That is the whole
problem.

In short, a **part** is one of those records, and the **family** is all parts of one series.

## The fix

### 1. No date is in two parts (A8 with different dates, A9)

- When a series is read, a part ends the day before the next later part of its family
  begins, whatever its stored rule says. Nothing is written, so all devices agree.
  Series that are doubled today are put right by this too.
- Only parts that are not deleted count. Deleting a part first writes that end into the
  earlier ones, so that their dates do not come back.
- A split never writes over an existing id: it takes `<id>.<date>-2`, `-3`, …. Parts are
  named `<series>.<date>`, also when a part is split again. Restoring a deleted part that
  was replaced this way gives two series from that date.

### 2. Ticks, cancels and moved dates follow their date (A7)

- A part also reads the per-date records that earlier parts of its family hold for its
  dates. Such a record is there only if a device wrote it without knowing of the split,
  so it wins over the part's own.
- Writing to a date removes those older records, so that the new value is the one shown.

### 3. The same split on two devices (A8 with the same date)

Both make `<id>.<date>`; only one of the two records is shown, and edits to the other are
hidden. After a sync, fields that were changed only in the hidden one are copied onto the
shown one, once. "Changed" means: different from what the part held when it was split
off, which it notes. If both changed
the same field, the shown one stays, as with any other entry.

This is the most intricate step and the rarest case: the same change from the same date on
both devices, then different edits, all before a sync.

### 4. Tests

- The known-failure tests for A7, A8 and A9 become normal ones, except the one below.
- The random three-device histories get more splits, and check that no date is listed
  twice and no tick or cancel is lost.

## What stays

- **A rename of the whole series** (also a new time, color or reminder) made on one device
  while the other splits it reaches only the earlier part. The later part has its copy, and
  telling a rename that did not know of the split from one that meant only the earlier part
  needs a look into the data's history. One test stays marked as known.
- A changed rule from an **earlier** date does not replace a later change: the later part
  stays from its date on. Today both are shown at once.

## Data format

No new fields apart from that note for step 3, but older builds would list other dates from
the same data. So the format goes from 13 to 14, and all devices need the new build.

## Order

1, 2, 3, each with its tests and a commit, then 4.
