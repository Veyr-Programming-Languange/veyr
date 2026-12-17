---
title: Automatic memory
description: "How VEYR handles memory automatically, reclaiming strings, lists, structs, and cycles without manual free calls or lifetime rules."
category: Architecture
order: 100
---

You never call `free`, set lifetimes, or write ownership rules in VEYR. The
runtime watches memory, frees values you can no longer reach, and handles
reference cycles too.

## How collection works

VEYR uses a conservative mark-and-sweep collector. Each block of memory has a
16-byte header:

- a `next` pointer in the list of all blocks;
- the data size with a low mark bit.

Starting points (roots) include the active machine stack, registered global
group ranges, and words inside marked data that look like pointers. The
collector:

1. works out the heap data range and ignores obvious non-pointers;
2. marks reachable blocks, using a list of work items to scan data until
   nothing is left;
3. keeps the live set sorted by address so pointer checks can use binary search;
4. moves unmarked blocks to free storage and clears marks for the next round.

Objects that refer to each other in a cycle are still collected because marking
follows reachability rather than counting references. The compiler does not
need to track ownership.

## Reusing freed memory

Unmarked blocks go into one of 64 separate free lists by size instead of one
long list:

- classes `0..31` cover exact sizes in steps of 8 bytes from 8 to 256 bytes;
- classes `32..63` cover powers of two from 512 bytes upward;
- requests above 256 bytes round up to a power-of-two capacity;
- the capacity is stored in the block header, and reused blocks are zeroed to
  their full capacity.

The free lists live in runtime state word 8 and are created on the first heap
allocation. Allocation takes the head of the matching list in constant time,
avoiding slow scans when many small blocks are freed. Sweeping scans only the
live list of all blocks and moves dead blocks into the free lists; free lists
are not traced.

## Checking collections

Set `VEYR_GC_STATS=1` when running a compiled program to print collection
statistics to the error output at normal exit:

```sh title="Terminal"
VEYR_GC_STATS=1 ./gc-demo
```

```text
gc: collections=3 live=435568 threshold=8388608
```

The runtime integration test in `compiler/tests/cli.rs` builds a program that
creates 200,000 unreachable cycles, keeps live global and stack values across
collections, and checks that collections happened while the heap threshold
stayed bounded. The command-line tool exits through direct system calls, so
`build` and `check` do not print memory statistics.

## Current scope

The collector is conservative and specific to this target; it is not a precise
generational or concurrent collector. It needs no annotations from you and
handles cycles safely, which is what programs can rely on.
