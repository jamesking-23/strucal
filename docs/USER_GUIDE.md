# StruCal User Guide

StruCal designs and checks structural members to the Eurocodes. Every number comes from one deterministic calculation engine. The same engine runs in the web Workbench (in your browser, through WebAssembly) and in the Windows desktop application. The calculation is the same on both and produces the same trace hash.

A PASS means only that the checks listed on the calculation sheet passed, within the scope shown on that sheet. A registered engineer must review every result before it is used.

## 1. Getting started

| Edition | How to open |
|---|---|
| Web | Open the site and choose **Launch Workbench**. No account is needed to calculate. |
| Desktop | Download the Windows installer from the landing page (**Download for Windows**). It updates itself from **Settings**. |

Your inputs are kept on your device: browser storage on the web, and a settings file on the desktop. An account adds cloud projects, revisions, review and approval, and the online assistant.

## 2. Accounts

1. Open **Account** and choose **Create account**. Enter a name, an email and a password of at least 8 characters.
2. You are signed in at once. StruCal does not send a confirmation email, so nothing can be delayed or lost in a spam folder.
3. Sign in on the desktop with the same email and password. The desktop keeps you signed in, storing the session in the Windows credential store.

There are two account tiers:

| Tier | What it allows |
|---|---|
| User | The normal account. |
| Developer | Platform maintainers. A Developer can see every project, promote other accounts to Developer and manage the assistant cache. The original Developer account is seeded by the platform. |

Two-factor authentication (an authenticator app) can be turned on from the Account page. An organisation can require it for checking and approving revisions.

## 3. Workbench layout

- **Module picker** (top left). Modules are grouped by discipline: Actions, Reinforced concrete, Structural steel, Timber, Masonry, and Foundations and geotechnics.
- **Inspector** (left). Inputs grouped by geometry, materials, loads and reinforcement. Units are shown on every field. An invalid entry is outlined and explained, and the calculation does not run on it.
- **Mode**. **Design** proposes reinforcement or a section. **Check** verifies one that you supply. Check is available where the module offers it.
- **Viewport** (centre). It has two tabs: **Section**, a dimensioned cross-section or plan, and **Loading**, the support and load model the module uses, annotated with your inputs only.
- **Calculation sheet**. Every step is shown with its clause reference, formula, substituted values and result.
- **Verification rail** (right). Overall PASS or FAIL, the utilisation η = Ed ÷ Rd of each check, and observations. η ≥ 0.85 is flagged for review.

### Reinforcement notation

Bars are written in the formal UK notation: **4H20** is four high-yield bars of 20 mm diameter, **H12 @ 150 B1** is 12 mm bars at 150 mm centres in the bottom outer layer, and **EF** means each face.

## 4. Modules (engine v0.18, 26 modules)

| Discipline | Module | Basis |
|---|---|---|
| Actions | Load combinations | EN 1990 Eq 6.10, 6.10a/b and SLS |
| Reinforced concrete | RC beam, RC column, RC wall, one-way slab, staircase | EN 1992-1-1 (design and check) |
| Reinforced concrete | Two-way slab | BS 8110-1 Table 3.14 / Eq 15 moment coefficients, with EN 1992-1-1 section design |
| Reinforced concrete | Punching shear | EN 1992-1-1 6.4 |
| Reinforced concrete | RC torsion | EN 1992-1-1 6.3 (thin-walled closed section) |
| Reinforced concrete | Prestressed beam | EN 1992-1-1 5.10, 7.2, 6.1 and 6.2: transfer and service stresses, decompression, ULS flexure and shear |
| Structural steel | Beam, column, beam-column, tension member | EN 1993-1-1 |
| Structural steel | Column base plate | EN 1993-1-8 6.2.5 and 6.2.8.2 (effective T-stub area) |
| Structural steel | Bolted connection, fillet weld | EN 1993-1-8 |
| Timber | Beam, column, tension member | EN 1995-1-1 (UK National Annex) |
| Masonry | Masonry wall | EN 1996-1-1 |
| Foundations | Pad footing, strip footing, raft strip | EN 1992-1-1, with the allowable bearing pressure supplied |
| Foundations | Pad footing (eccentric) | EN 1997-1: eccentricity limit, overturning (EQU) and sliding (DA1-1) |
| Foundations | Retaining wall | EN 1997-1 / EN 1992-1-1 (Rankine) |

### Why the two-way slab uses BS 8110 coefficients

EN 1992-1-1 does not give moment coefficients for two-way slabs; it allows any valid elastic or plastic analysis. StruCal uses the BS 8110-1 Table 3.14 coefficients for restrained panels (and Eq 15 for simply supported panels). These are yield-line based and widely published, including in The Concrete Centre's Eurocode 2 design guides. The sections are then designed to EN 1992-1-1. Choose the edge case (1 to 9) that matches the continuity of your panel; the Loading tab marks continuous edges with a heavy line.

## 5. Saving, exporting and printing

| Action | What it does |
|---|---|
| **Export** | Saves the calculation sheet as a Word document (.doc) or an HTML file. Local projects export as JSON from the Project page. |
| **Print / PDF** | Prints the sheet with the trace hash in the footer. |
| **Import .json** | Restores a local project file. |

A cloud project (signed in) stores drafts and revisions. A saved revision is immutable, and later edits show what changed downstream compared with it.

## 6. Projects, roles and review

Create a project from **Account → Projects**. Choose **Personal** (your own workspace) or one of your organisations. You become the project **Admin**.

| Project role | Can do |
|---|---|
| Admin | Everything, including adding members and changing their roles |
| Approver | Approve revisions that have been checked |
| Checker | Check submitted revisions (recommend approval, request changes or reject) |
| Designer | Edit drafts and submit revisions |
| Viewer | Read only |

Nobody can check or approve their own revision. Every action is written to the organisation's audit log, which is a hash chain and cannot be edited. Organisation members without an explicit project role receive a role mapped from their organisation role.

## 7. The StruCal Assistant

Open it with the **Assistant** button. Answers are always plain text and show where they came from:

| Label | Meaning |
|---|---|
| **Offline · engine** | Answered on your device by the engine. No internet is needed and no account. |
| **Cached answer** | The same general question was answered before and checked against the same key numbers. |
| **Online · AI explanation** | Written by the online model from StruCal's own facts. Requires sign-in. Check it against the calculation sheet. |

Things you can type at any time:

| Type | Examples |
|---|---|
| Bar areas | "area of 4H20", "H12 at 150 per metre" |
| Materials | "properties of C30/37", "fy of S355" |
| Quick values | "moment for 10 kN/m over 6 m", "self weight of a 300x600 beam", "ULS load gk 5 qk 3" |
| Conversions | "convert 100 kN to kips" |
| Your result | "does it pass", "which check governs", "what is failing" |
| Commands | "open punching shear", "set depth to 600", "reset inputs" |
| Greetings | Local phrasing such as "oli otya" or "gyebale ko" works too. |

The assistant explains results; it never changes a result or approves a design. **Propose inputs** reads a description and shows the suggested values next to the current ones. Nothing is applied until you press **Apply**.

The web edition understands loosely worded commands using a small language model that runs on your device. The desktop matches the same commands by keywords.

## 8. Troubleshooting

| Symptom | What to do |
|---|---|
| "YOU ARE OFFLINE" in the assistant | Only online answers need a connection. Offline commands keep working. |
| "today's online assistant allowance" | Each account has a daily allowance, which resets at midnight UTC. Cached and offline answers are not counted. |
| A field is outlined red | Its text is not a number or is out of range. The message names the problem. |
| "Two-factor authentication required" | Verify your authenticator code on the Account page, then retry the check or approval. |
| The desktop shows an update | Open **Settings → Check for updates**. The installer keeps your settings. |
