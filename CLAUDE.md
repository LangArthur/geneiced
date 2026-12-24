# Working notes for AI agents

Source of truth for requirements: ARCHITECTURE.md. This file records conventions and requirements.

## Requirements

- Before starting a new task, always check remaining token usage for this session, to avoid beeing stoped in the middle of a step. I think stopping around 95% of usage is good, but you can stop a bit earlier if it seems to optimistic.
- When finishing implementing a feature, do a code review before making a summary to the user. Make sure all changes have been properly tested/have unit tests.
- The project is in constant evolution: keep room for evolution in the code architecture.
- When `ARCHITECTURE.md` does not answer a question, ask instead of guessing.
