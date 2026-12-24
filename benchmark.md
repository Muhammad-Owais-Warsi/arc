# Arc benchmarks

> Arc is ready in 0.45 s with 40 MB of memory. Measured against Postman, Insomnia, Bruno, Yaak and Hoppscotch on the same Windows machine.

Measured 24 December 2026 on GitHub Actions, Windows Server 2025, a fresh machine for every run. Lower is better everywhere.

## Start

Medians of four launches, after a first launch that each app spends on setup. Text cursor blinking is turned off in Windows first, for every app.

| App | Version | Window appears | Ready | Memory | Idle CPU | Processes | Install size |
|---|---|---|---|---|---|---|---|
| Arc | 0.1.1 | 0.13 s | 0.45 s | 40 MB | 0.7% | 1 | 62 MB |
| Yaak | 2026.9.1 | 1.10 s | 1.48 s | 272 MB | 1.5% | 9 | 171 MB |
| Hoppscotch | 26.11.1-0 | 0.98 s | 1.62 s | 350 MB | 0.9% | 7 | 66 MB |
| Insomnia | 13.5.0 | 1.56 s | 3.92 s | 668 MB | 0.6% | 7 | 1.81 GB |
| Bruno | 4.4.0 | 3.06 s | 4.13 s | 469 MB | 0.3% | 4 | 598 MB |
| Postman | 12.42.3 | 0.81 s | 4.36 s | 428 MB | 0.5% | 5 | 769 MB |

## Large responses

Each app sends a request to a local server that answers with 1, 10 and 50 MB of JSON, three times for each size. Time runs from Send until the app's CPU stays under 5% for 2 seconds, and the table shows the middle of the three, with peak memory. Yaak shows responses over 2 MB only after a click, so at 10 and 50 MB its time is for a notice, not the response.

| App | Version | 1 MB | 10 MB | 50 MB |
|---|---|---|---|---|
| Arc | 0.1.1 | 0.36 s, 62 MB | 0.36 s, 80 MB | 0.82 s, 199 MB |
| Postman | 12.42.3 | 1.45 s, 738 MB | 2.65 s, 1187 MB | 0.87 s, 985 MB |
| Insomnia | 13.5.0 | 4.05 s, 781 MB | 0.98 s, 792 MB | 5.01 s, 808 MB |
| Bruno | 4.4.0 | 2.95 s, 694 MB | 21.79 s, 1304 MB | 33.13 s, 1900 MB |
| Yaak | 2026.9.1 | 1.41 s, 357 MB | 0.59 s, 379 MB | 0.99 s, 347 MB |
| Hoppscotch | 26.11.1-0 | 1.62 s, 632 MB | 4.67 s, 1302 MB | 25.78 s, 3390 MB |

## Check it

- [How to run it](https://github.com/Muhammad-Owais-Warsi/arc/blob/master/bench/README.md)
- [The results](https://muhammad-owais-warsi.github.io/arc/results.json)
- [Start run on GitHub](https://github.com/Muhammad-Owais-Warsi/arc/actions/runs/51613888415)
- [Large-response run on GitHub](https://github.com/Muhammad-Owais-Warsi/arc/actions/runs/51613912797)
