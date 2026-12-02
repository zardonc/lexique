# Lexique MD3E design review

The three-theme ink-and-paper identity, serif French headwords, asymmetric dictionary layout, and shared search/navigation are retained. The polished copy improves reading clarity and makes the existing prototype easier to operate with a keyboard and in compact windows.

| Finding | Change |
| --- | --- |
| The landscape and texture compete with definitions. | Reduced artwork and grain opacity; made reading cards more opaque while retaining the original embedded painting. |
| French definitions and Chinese translations share a dense line. | Put translations on their own line; kept examples together in quiet, consistently outlined reading blocks. |
| At 390 px the studio toolbar is 461 px wide and the application header is 442 px wide. | Split the compact studio toolbar into two rows and prioritize search in the application header. Both now fit 390 px. |
| Collapsed navigation and several icon buttons have no accessible name. Some form fields are unlabeled. | Added accessible names, pressed/expanded states, visible focus rings, field labels, and keyboard-operable notebook rows. |
| The source-information dialog does not manage keyboard focus. | Added initial focus, background isolation, Tab wrapping, Escape dismissal, and focus restoration. |
| The first notebook edit after saving re-renders the editor and loses focus. | Restore editor focus and selection after that render. |
| Compact controls and motion preferences are inconsistent. | Increased shared control sizes, added touch targets, and respected reduced-motion settings. |

## Verification

- Inline JavaScript syntax: passed with Node vm.Script.
- Browser checks: all 15 views in all three themes at 390 × 844, 820 × 900, and 1280 × 800; 146 assertions passed per viewport.
- The same 146 assertions passed in the 410 px mini-window preset at a 1280 px browser width.
- Checks cover page overflow, visible button names, form names, dialog keyboard handling, notebook focus/selection, keyboard record controls, and toolbar fit.
- All 15 workflow-state examples opened without page overflow at desktop width.
- Visual inspection: original and polished desktop dictionary views, polished phone dictionary view.
- Source comparison: 192 added lines and 37 removed lines; original attachment and embedded painting preserved.
- Browser tooling used an image-free copy for interaction checks and a reduced-resolution copy of the same artwork for visual captures. The deliverable retains the original full-resolution artwork.

The browser regression check is saved at [ui-prototype-browser-check.js](docs/ui-prototype-browser-check.js). Run its contents in the prototype's browser console; it returns the assertion count and throws on failure. It exercises in-memory sample notebook state and restores the edited note text.

## Limits

This is a standalone HTML prototype; application code and learning data were not changed. Existing mock actions and sample content remain. Tailwind and web fonts still load from external CDNs. No native application, real service, speech-quality, offline, or cross-browser acceptance was performed. Application lint, typecheck, and build were not run because no application source was edited. The Impeccable CLI was unavailable; visual and browser checks were used.
