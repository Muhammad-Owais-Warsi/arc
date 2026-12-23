# Stress Tests

A stress test sends the same request many times and shows how your server copes.

## Run One

Save the request first. Then press `Ctrl+Shift+Enter` (`Cmd+Shift+Enter`), or select the arrow next to **Send** and choose **Stress Test**.

Set:

- **Per second**: from 1 to 500 requests a second. The default is 5.
- **Seconds**: from 1 to 30. The default is 10.

Select **Start**. You can **Stop** at any time.

Each request waits up to 5 seconds for an answer. Cookies from responses aren't saved during a test.

> **Warning**: Only stress test servers you own or have permission to test.

## Read the Results

- **Summary**: requests sent, failures, the rate actually reached, the average, p50, p95 and p99 times, the slowest request and the data received.
- **Charts**: response time over time, requests per second, how long requests took, and results by outcome. Select part of a chart to filter the list.
- **Lists**: every request, the slowest ones and the errors. Select one to see its timing and response.

Arc warns you if your computer couldn't keep up with the rate you asked for.

## Share the Results

| Action | Gives you |
|---|---|
| Copy Summary (`Ctrl+Shift+C`) | A Markdown summary |
| Export HTML Report… | A single file you can open in any browser |
| Export JSON… | Every result, for scripts |
| Export CSV… | Every result, for spreadsheets |
