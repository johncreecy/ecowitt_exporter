# Contributing

Bug reports, ideas and changes are welcome in [Issues](https://github.com/johncreecy/ecowitt_exporter/issues). For a larger change, open an issue first, so the idea can be agreed on before you spend time on the code.

If something is missing from the metrics, include your gateway model and the output of `curl -s http://<gateway>/get_livedata_info`. Remove sensor IDs, names and addresses you would rather not share.

For a security problem, do not open an issue. Report it privately, see [SECURITY.md](SECURITY.md).

## AI tools

Using AI tools to write a change is fine, the maintainer does the same, see [How it is built](README.md#how-it-is-built). The same principles apply to every change, whoever or whatever wrote it:

- A human drives the design, and knows why the change is made and what it does.
- A human has read and refined every line, and can explain it.
- It has been validated: the checks below pass, and a change to what the exporter reads or reports has been tried against a real gateway.
- It is small and focused, and written like the code around it.

A change that was generated and sent without being read, run and tested may be closed without a review.

## Before you send a change

`scripts/build.sh test` runs what CI runs: fmt, clippy, the tests and the dependency check. It only needs Docker.

- A new behavior comes with a test. Tests go in `tests/`, and use the fake gateway in `tests/common`.
- Keep real sensor IDs, IP addresses and names out of the change, including the responses in `tests/data`.
- A flag or metric that is new or changed is explained in the README.

## License

ecowitt_exporter is licensed under the [Apache License 2.0](LICENSE). A change you send is licensed under it too.
