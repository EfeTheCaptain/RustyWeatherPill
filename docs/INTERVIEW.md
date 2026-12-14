verdict: pass
## Transparent capsule background — questions sent to user 2026-12-14

Q1 Hover: (A, rec) subtle translucent capsule only while mouse over, invisible at rest. (B) No hover change at all.
Q2 Readability: (A, rec) same text colors, smoother edges, no shadow. (B) Subtle dark shadow behind text.
Q3 Click area: (A, rec) whole capsule area clickable/draggable even when invisible. (B) Only the letters/icons clickable.
Q4 Scope: (A, rec) pill only; forecast popup unchanged. (B) Pill + forecast popup too.
Q5 Assumptions: new on/off setting in Settings ("Transparent background"), OFF by default (today's look unchanged), no slider, no new dependencies, takes effect on Save.

## Transparent capsule background — user answers 2026-12-14 13:25

Q1 Hover: "the widget not invisible background is. When hovered slight white highlight would alright. Make it look natural as modern buttons do."
Q2 Readability: "Same colors, no shadow (Recommended)"
Q3 Click area: "Whole capsule area (Recommended)"
Q4 Scope: "Pill only (Recommended)"
Q5 Assumptions: "stale question, other choice overwritten this already"

## Transparent capsule background — final approval answer 2026-12-14

User answered: "No — change something first" to the all-assumptions yes/no. Awaiting what to change before any coder dispatch.

## Transparent capsule background — scope change 2026-12-14

User said: "no ON/OFF for transparent background. It's the only option."
Interpretation to confirm: NO toggle/setting at all — the capsule background is always invisible, period. No Settings entry, no config field, no way back to solid.

## Transparent capsule background — confirmed 2026-12-14

User confirmed: "Yes — always invisible". NO on/off toggle, NO Settings entry, NO config field. Solid background removed for everyone. Hover: faint white glow. Whole capsule clickable.

## FEATURE C bugfix — corrected plan questions 2026-12-14

H4 tray: (A, rec) tray left-click opens forecast whenever pill exists. (B) Leave tray gating unchanged (rendering fix only).
Assumptions: no new setting/UI/labels, existing saved settings untouched, ARGB surface + premultiply fix, alpha=1 rest capsule, hover glow, present after positioning.

## FEATURE C bugfix — user decisions 2026-12-14

H4 tray: "Well it opening something before. So don't recreate anything new just fix previously working feature"
Interpretation: RESTORE previous tray left-click behavior (before transparent change); do NOT invent new gating. Planner to verify what previous behavior was (git history/blame: WM_LBUTTONUP -> toggle_forecast when pill off per SPEC s10.3) and spec restoration only if transparent work actually broke it; if it never worked with pill on, leave tray logic untouched and say so in spec.
Fix plan: "Yes — build corrected fix (Recommended)"

## 2026-12-14 05:47:49
- Question: Save applies changes and closes window; if Save should leave window open, what should Cancel/X mean?
- USER SAID: 'Apply and stay open'
- Question: Turkish "Show pill in taskbar" text too long for fixed button — grow, wrap, or fixed wider?
- USER SAID: 'if wrap possible, wrap, if not whatever works'

## 2026-12-14 06:09:53 - settings assumptions decision
- USER SAID: 'Apply right away (Recommended)'
- USER SAID: 'Rename immediately'
- USER SAID: 'Widen button instead'
- USER SAID: 'Leave others alone (Recommended)'
- USER SAID: 'Yes, a bit taller (Recommended)'
- USER SAID: 'Yes, Esc cancels (Recommended)'
- USER SAID: 'Skip second apply (Recommended)'
- USER SAID: 'Allow extra fixes'
