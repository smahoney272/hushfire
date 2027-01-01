# When a child may be at risk

What to do when a report, or anything else, suggests that someone is sexually abusing or grooming a
child, or that a child is in danger. It covers other urgent reports briefly at the end.

This isn't legal advice ([why that matters](README.md)). The law was last checked on 23 December 2026.

## If a child is in danger now

1. **Call the police: 999 in the UK, 911 in the US, 112 in the EU.** If you know where the child is, say
   so. If you don't, call your own local police anyway.
2. **Then follow the steps below.** Don't wait to finish them first, or for anyone's permission.

"Now" means abuse that's happening, a meeting that's been arranged, or a threat to someone's life.

## Before you open

Do this while nothing is wrong. Registering in particular can take days.

- [ ] **Choose who handles these reports,** and someone to cover for them. Both need to be operators
      ([how](../../deploy/README.md#reports)). Agree who looks each day, including holidays.
- [ ] **Make sure you hear about them.** Have your monitoring alert you when the server's log says
      `an URGENT report was made`. Hushfire doesn't send alerts itself.
- [ ] **Find out whom you must report to,** from the table below, and register.
- [ ] **Choose a safe place for records,** outside Hushfire, that only those people can open.
- [ ] **Decide whether adults can upload photos.** They can unless you turn off `photos` in your safety settings. If
      they can, your site may one day hold a photo that's a crime to have, and nobody checks them first.
- [ ] **Fill in the [risk assessment](risk-assessment.md).**
- [ ] **Try it once.** Send a made-up report from `/report`, marked as a test, and see how long it takes
      someone to notice.

### Whom to report to

| Where you run it from | Report to                                                                                                      | Prepare by                                                                                                                                                                                                                                                                                  |
| --------------------- | -------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| The UK                | The National Crime Agency (NCA), through its [industry reporting portal][nca]. Its size doesn't excuse a site. | [Registering][nca-register]. You must register before your first report, and requests are only looked at on weekdays.                                                                                                                                                                       |
| The US                | NCMEC's [CyberTipline][tipline]                                                                                | Asking NCMEC about registering as a provider, at `espteam@ncmec.org`. Until then, use the [public form][tipline-form] or call 1-800-843-5678, at any hour.                                                                                                                                  |
| Anywhere else         | Your own police, or whoever your country's law names                                                           | Finding out who that is. If you have many players in the UK, or aim your site at them, UK law may apply too: you'd report what's linked to the UK. Try [Ofcom's checker][ofcom-checker]. We couldn't confirm whether US law binds sites run from elsewhere, but anyone can report to NCMEC. |

**Don't send the same thing to both the NCA and NCMEC.** The NCA asks sites that already report to NCMEC
to carry on, and not to report twice.

## When a report arrives

Look within a day, and at once if you can. The clock starts when you become aware of it, including
when a player tells you. You don't have to be sure, and it isn't your job to investigate.

### 1. Read it and claim it

Open it at `/moderation`, where urgent cases come first, and claim it. Read the evidence.

- **Don't open links** in the evidence, or search for the material. In many countries it's a crime to
  view or copy images of child abuse, even to check them. Report the address as it's written.
- **A photo that was reported stays closed until you open it,** and each time is logged. Open it only if you can't
  tell what to do without it. If you've seen that it's child abuse, don't open it again, and don't save it. Whoever
  you report it to can have it from the file below.
- **A reported chat message comes with up to 20 before it and 5 after,** from the same channel. The report has its own
  copy. Moderators can't read the rest of the room's chat, which goes after 30 days unless you
  or the space chose another time. If the police may want it, ask whoever
  runs the server to [keep a backup](backups.md#how-long-theyre-kept).
- **Don't take screenshots, forward it or post it** in your team's chat. Tell only those who need to know.
- **Don't contact the person reported, or play along with them,** to find out more.
- **If the report came from a child,** thank them, and don't question them.

If it's plainly a mistake or a joke about the game, close it and say why. If you're unsure, treat it as
real.

### 2. Keep the evidence

1. **Hold the case,** under **Keeping this case**, the day it arrives. Give the reason without naming the
   child. Only an operator can do this. It keeps the reports, which would otherwise go a year after the
   case is closed. It also copies the account's details, which would go seven days after the person
   deletes their account.
2. **Open the whole game if you need it,** under **Open the whole game**, and write down what matters.
   A hold doesn't keep the game, which goes when its room is deleted.
3. **[Stop backups expiring](backups.md#how-long-theyre-kept)** if one holds something the case has lost.

### 3. Keep people safe

- **Don't rely on the automatic hold.** An adult reported for child safety while signed in can't send
  messages or friend requests to anyone under 18 until the case is closed. They can still
  play with them, and talk to them in a game. They're also told about it, so they may already know
  that someone reported them.
- **Ban the account, and lock the room,** since a ban doesn't stop someone coming back signed out. If
  you've already spoken to the police, ask first whether they'd rather you waited.
- **Take the photo down, if that's what was reported,** from the case. It goes from their profile and every room. The
  report keeps its own copy, so you lose no evidence.
- **Write the reason carefully.** The person banned reads it word for word. Say which rule they broke.
  Leave out who reported them, and that you've told anyone.

### 4. Report it

How soon depends on the danger. UK law sets these, and they're a good guide anywhere:

| The danger                                                  | Report it                                  |
| ----------------------------------------------------------- | ------------------------------------------ |
| Someone's life, or serious harm, now                        | Immediately: call 999, then use the portal |
| Serious harm soon, or a child who needs protecting urgently | As soon as you reasonably can              |
| Neither                                                     | Without undue delay                        |

In the US, it's "as soon as reasonably possible" after you know. If you don't have everything, send what
you have: the NCA takes a second report that adds to the first.

**Grooming counts, not only images.** So does trying to meet a child, or sexual messages to one.

**Download the evidence** on the case's page, under **Report it to the police or someone else outside**.
It's one file, which opens in any text editor. Send it only the way they ask you to, keep it in your safe
place, and delete it when you're done.

Include what you have of:

- [ ] who you are and how to reach you, day and night;
- [ ] how urgent it is, and why;
- [ ] what was said or shared, word for word, with dates, times and the time zone;
- [ ] how you found out, and when;
- [ ] the names the person used, and their account's id, email address or Discord id;
- [ ] when the account was made, and when, on what and roughly where it was signed in;
- [ ] the age they gave, and the child's, saying that nobody checked them;
- [ ] anything that suggests where either of them is.

**Say what you don't have.** The NCA's form asks for the internet addresses someone signed in from.
Hushfire doesn't keep them. Your proxy or host may, for a short time, so look there the same day.

### 5. Write down what you did

**Record it on the case's page,** in the same place as the evidence: whom you told, when, and their
reference number. Only operators see that. It holds the case too, if you hadn't already.

Also keep a record in your safe place, because the case won't last as long as some of it must:

```text
Case id:
When we were told, and how:
Who dealt with it:
Why we thought it was, or wasn't, child sexual abuse or grooming:
What we did to keep people safe, and when:
Reported to, when, and their reference number:
What we kept, and where:
Keep until:
```

Close the case when there's nothing left to do. Tell whoever reported it that you've acted, and no more.
Operators can still find it on the moderation page, under the closed cases on hold.

### 6. Keep it as long as the law says

|     | What to keep                                                                            | For                      |
| --- | --------------------------------------------------------------------------------------- | ------------------------ |
| UK  | What you reported, the content, why you judged it to be abuse, and the person's details | One year from the report |
| UK  | The report's reference number                                                           | Five years               |
| US  | What you reported                                                                       | One year from the report |

The police may ask for longer. Keep it secure, and let as few people as possible see it. End the hold
once nobody needs it, and delete your copies.

Ending the hold deletes the copy of the account's details, so don't do it early.

**If the police contact you,** check who they are by calling the force on a number you looked up yourself.
Ask for the request in writing, and get advice about what you must give them.

### 7. Look after yourselves

These reports are hard to read. Share the work, take breaks, and stop if you need to. In the UK, the
[Professionals Online Safety Helpline](https://saferinternet.org.uk/professionals-online-safety-helpline)
helps people who work or volunteer with children, on weekdays.

## What the evidence has

- **`reports`:** what each person who reported it wrote, and what was on their screen at the time.
  If the person had a photo that the reporter could see, or the photo is what they reported, it's under `photo`, as a
  JPEG in base64. **So the file itself may be child abuse material.** Keep it encrypted, and don't email it.
- **`account`:** the details of the account it's about, twice. `when_held` is how it was when you held the
  case, and `now` is how it is today. Each has its id, its email address or Discord id, the month and year
  of birth they gave, and where it was signed in.
- **`actions`:** what your team did, including private notes.
- **`room` and `game`:** where it happened.

Times end in `Z`, which means UTC, except those inside `evidence`, which count seconds since 1970.

**If `account` is empty,** the person wasn't signed in, or their account was deleted before the case was
held. Hushfire then knows only the name they used and the room.

## Other urgent reports

- **Threats to someone's life, or of suicide:** call the emergency number if it could be now. In the EU,
  a site must tell the police promptly if it suspects a crime that threatens someone's life or safety,
  whatever the site's size. If someone may hurt themselves, give them a helpline for their country, such as
  from [Find a Helpline](https://findahelpline.com).
- **Intimate images shared without consent:** it may be a photo on someone's profile, a link or a
  threat. Take a photo down from its case. Remove it, and any copies you know of, within 48 hours of being asked, which
  US law requires of many sites. Someone may upload it again after changing it a little, so look out for that. Tell the
  person about [StopNCII](https://stopncii.org) if they're an adult. If the picture was taken when they
  were under 18, it's child abuse material: follow the steps above, and tell them about
  [Take It Down](https://takeitdown.ncmec.org). Neither asks them to upload the picture.
- **Child abuse images on another site:** report the address to the
  [Internet Watch Foundation](https://www.iwf.org.uk/en/uk-report/), which takes anonymous reports.

## Where this comes from

- UK: the [Online Safety Act 2023, section 66](https://www.legislation.gov.uk/ukpga/2023/50/section/66),
  the [reporting regulations](https://www.legislation.gov.uk/uksi/2026/268/contents/made) (in force since
  7 April 2026) and [Ofcom's guide to the duty][ofcom-duty].
- US: [18 U.S.C. 2258A](https://www.law.cornell.edu/uscode/text/18/2258A) on reporting,
  [2258B](https://www.law.cornell.edu/uscode/text/18/2258B) on limiting who sees the material, and the
  [TAKE IT DOWN Act](https://www.congress.gov/119/plaws/publ12/PLAW-119publ12.htm) on intimate images.
- EU: the [Digital Services Act, article 18](https://www.eu-digital-services-act.com/Digital_Services_Act_Article_18.html).

[nca]: https://www.nationalcrimeagency.gov.uk/what-we-do/crime-threats/child-sexual-abuse-and-exploitation/the-child-sexual-exploitation-abuse-industry-reporting-portal
[nca-register]: https://www.nationalcrimeagency.gov.uk/who-we-are/publications/803-how-to-register-your-organisation-for-the-child-sexual-exploitation-and-abuse-industry-reporting-portal
[tipline]: https://www.missingkids.org/gethelpnow/cybertipline
[tipline-form]: https://report.cybertip.org/
[ofcom-duty]: https://www.ofcom.org.uk/online-safety/illegal-and-harmful-content/duty-to-report-child-sexual-exploitation-and-abuse-csea-content-know-the-rules-and-how-to-comply
[ofcom-checker]: https://www.ofcom.org.uk/online-safety/illegal-and-harmful-content/check
