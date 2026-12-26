# Entity: Job Schedule

A job is tried again (story: specs/jobs.feature # Retry), and one is given up (story: specs/jobs.feature # Cancel).

## Properties

| Property | Type |
| -------- | ---- |
| id       | UUID |

```mermaid
erDiagram
    JobSchedule {
        UUID id PK
        String phantomField
    }
```
