# 0161. Blurring what's behind someone

- Status: Accepted
- Date: 2026-12-31

## Context

[ADR 0157](0157-cameras.md) left what's behind someone in their camera's picture. Browsers have a way to ask the system to blur it, but it isn't one that a page can count on. So something has to find the person in each picture.

MediaPipe's image segmenter does that in a browser, with a model of 250 KB. Both are under Apache-2.0, the model by [its card](https://storage.googleapis.com/mediapipe-assets/Model%20Card%20MediaPipe%20Selfie%20Segmentation.pdf). From version 1.0 the library sends Google, by itself, what it's used for. Version 0.10.35 doesn't, and is the last before 1.0.

## Decision

- **Someone can have what's behind them blurred,** which is off until they choose it and kept on their device.
- **It's done on their device,** with MediaPipe 0.10.35 at exactly that version. A test fails if a later one has any address in it.
- **Everything comes from the instance,** about 4 MB the first time, or 12 MB where the web server doesn't compress it, and only for someone who turns it on.
- **What isn't blurred is never sent.** If it can't be done, the camera is turned off and they're told.
- **The background is drawn 28 pixels wide and stretched again,** which works in every browser and leaves nothing to read.
- **It takes no more than about a third of a slow device's time,** so its picture moves less smoothly there.

## Consequences

- We stay on a version that gets no more fixes. It sees only the player's own camera, on their own device, so a fault in it reaches nobody else.
- The edge of a person isn't exact, so something close to them can be seen. The app says so.
- It says nothing of who someone is, and the model isn't made for that.

- We tried it on the photographs in the model's card, in Chromium without a graphics card, where it made about 12 pictures a second. Nobody has tried it on a phone or in another browser.

## Alternatives considered

- **The newest version, with its reports turned off.** We found no setting for that.
- **LiveKit's own blurring.** It's made on the same library, and is one more thing to keep.
- **Only the browser's own way.** Most people wouldn't have it.
