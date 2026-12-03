# Decisions the load reads

The load does not guess. Each file here is a decision people made, and
the load refuses to run without it.

- `retired-statuses.csv` (D02): what each status V1 retired, and still
  holds, becomes in V2. The sales team's call (Chapter 7, P05). Decided
  2026-11-23: Back Order to In Production (31 orders, 2017–18), On Hold
  to Expired (12 quotes, 2018). Each row's old value goes into the
  import's audit row.
- `merges.csv` (D03): which record of each of the 14 duplicated
  customers survives (P04, Sam Okafor and the reps). Written by
  `cairn-etl duplicates` with Decision 6's rule (more orders survives;
  a tie goes to the longer-standing customer) and accepted 2026-11-23.
  Only the first two columns are read; the names and order counts are
  there for the people checking it. The loser's orders, quotes,
  contacts, activities, returns and phone messages move to the
  survivor, and its Notes are added to the survivor's.
- `reps-entra.csv`: the directory sign-in name of each of the ten
  active reps, without the domain. The load adds `CAIRN_UPN_DOMAIN`
  (default `cairnsystems.example`, the Entra stub's), so a real
  tenant's name is never committed. The load refuses a link to a rep
  who has left, and an active rep with no link.
