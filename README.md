# Pronto

Pronto is a small webserver that lists multiple game servers and selects an appropriate one for the
clients. This enables load balancing and status reports.

Pronto has a small [REST Api](open-api-v1.yml) that allows quick access to the information.

## Tests

```sh
cargo test
```

Tests that need a database are skipped by default. To run them, point `DATABASE_URL` to an empty
PostgreSQL database and include the ignored tests:

```sh
DATABASE_URL=postgres://postgres:password@localhost:5432/pronto cargo test -- --include-ignored
```
