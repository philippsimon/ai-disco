# 0001. Record architecture decisions

- Status: Accepted
- Date: 2026-12-18
- Deciders: Philipp (owner), Claude (agent)

## Context

The project is built mostly by AI coding agents working in parallel. Agents
start without memory of earlier sessions, so the reasons behind decisions must
live in the repository.

## Decision

We keep ADRs in `docs/adr/`. Behavioural requirements live in OpenSpec
(`openspec/specs/`), planned work in OpenSpec changes (`openspec/changes/`).
ADRs explain *why*; specs explain *what*.

## Consequences

Agents read `AGENTS.md`, the ADR index and the relevant specs before changing
code. Decisions that need the owner are marked `Proposed` until answered.
