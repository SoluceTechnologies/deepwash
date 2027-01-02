# Status: the state of the computer

```bash
deepwash status
```

The page shows the processor, memory, disks, network, graphics card, temperatures, fans, battery and the programs that use the most, and is renewed each second. **It only looks: no program is stopped and nothing is changed.** `→` shows everything that was read, and why something is not available.

![Status: processor, memory, disks, network, sensors, battery and programs of a laptop, with a score of 100](pictures/status.svg)

The score starts at 100, and every point that it loses has its reason beside it:

| What costs points | Points |
|---|---|
| A disk of 10 GB or more has less than 10 % free, less than 5 %, or less than 1 GB. Only the worst disk counts | 10, 25, 40 |
| Less than 15 % of the memory is available, or less than 5 % | 10, 25 |
| More than half of the swap is used while memory is short | 10 |
| The processor is more than 90 % busy in three samples in a row | 10 |
| A sensor is above its own limit | 25 |
| The battery holds less than 80 % of its first capacity, or less than 60 % | 5, 10 |

What could not be checked costs nothing, and is named beside the score. Good to know:

- macOS and Windows do not tell everything here. Windows gives no temperatures, fans, load average or swap use, and macOS no fans. Graphics cards and the activity of the disks are read on Linux only, and few cards tell their use.
- The sensors of Linux have names in plain words where the documentation of their drivers allows it. `→` shows their own names too. The "cooling value" of an AMD processor steers its fans, and is no real temperature.
- A disk on a server is named, and never asked: it may not answer.
- The share of a program is the one of the whole processor, all cores together.
