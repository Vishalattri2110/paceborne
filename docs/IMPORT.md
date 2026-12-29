# Files that can be read and written

The code is in `crates/formats`. It decides by the content of a file and not by its name. A damaged file gives a plain message. In an archive, one broken file does not stop the others.

| File | Read | Write | Checked with |
|---|---|---|---|
| GPX 1.1 with heart rate, cadence, power and temperature | activities, routes, places | activities, courses | made-up files, round trips |
| TCX | activities with laps, courses with turn cues | the same | made-up files, round trips |
| FIT | activities, courses, scales, daily monitoring, sleep stages | activities, courses, workouts | round trips; about 40 public test files of real devices; our activities and courses were read by a second, independent decoder |
| `.gz` and `.zip` | any of these inside | `.zip` | made-up files |
| Account archive with `activities.csv`, known by its columns or by its folder `activities` | activities with their names, notes and gear, activity files, routes | | made-up archive |
| Account archive of a wrist tracker, older form (`Global Export Data`) and newer form (`Physical Activity_...`, `Health Fitness Data_...`) | steps, distance, energy, heart rate, resting heart rate, sleep, weight, exercises and more | | made-up archive |
| Account archive with `Daily activity metrics` or `All Sessions` | days, sessions, activities, weight, sleep | | made-up archive |
| Garmin archive | FIT files, activity list, days, nights | | made-up archive |
| Apple Health `export.zip` or `export.xml` | values, sleep, workouts with their ways | | made-up archive, also one of 1.6 GB |
| Any table with a line of names | daily values or activities | | made-up tables |

The folders above these can have any name.

**The account archives have not been tried with a real export yet.** Their form was put together from public descriptions, and the makers change it from time to time. If something is missing after an import, please report the names of the files and columns, without your values.

## Good to know

- On computers the app can watch a folder: every activity file that appears there is imported once. Switch it on under Settings, Your data.
- `activities.csv` can have the names of its columns in the language of the account. Set it to English before you ask for the archive.
- The older form of the tracker archive has weight in pounds and most times in UTC. Sleep and weight have the time on the wall, so the time zone of your device is used for them.
- Heart rate from trackers is joined to one value a minute, counts to sums of 15 minutes.
- Some archives hold the same day twice, in an old and a new form. It counts once.
- Garmin's list of activities has an energy value without a unit. It is left out.
- FIT counts whole seconds and whole degrees. GPX needs positions, so indoor activities are written as TCX or FIT.
- The same activity from two files is found when both start within two minutes and agree within 5 % in time and distance, or when they share more than 70 % of their time.
