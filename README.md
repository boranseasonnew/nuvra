<p align="center">
  <img src="assets/nuvra.png" width="104" height="104" alt="Nuvra’s pixel fox perched on a lowercase n">
</p>

<h1 align="center">Nuvra</h1>

<p align="center">
  A desktop browser project for people who like a quiet interface and a fast keyboard.<br>
  Block trackers by default, see what a page tried to load, and make every shortcut your own.
</p>

<p align="center">
  <strong>Planning</strong> &nbsp;·&nbsp; Windows x64 first &nbsp;·&nbsp; No builds yet
</p>

<p align="center">
  <a href="docs/ROADMAP.md">Roadmap</a> &nbsp; / &nbsp;
  <a href="docs/ROADMAP.md#first-build">First build</a> &nbsp; / &nbsp;
  <a href="docs/ROADMAP.md#release-checks">Release checks</a>
</p>

## What we're designing

Imagine opening a link, checking what was blocked, then jumping back to a tab you opened yesterday. That's the first workflow we want to get right.

| When you want to… | Nuvra should let you… |
| --- | --- |
| See who tried to track you | Open a site panel with blocked requests grouped by domain. |
| Fix a page that won't load | Relax protection for that site and undo the exception in one click. |
| Find a tab without reaching for the mouse | Open a command palette, type part of the title and press Enter. |
| Share a shorter link | Copy a cleaned URL without changing the page you're on. |

## Privacy defaults

Our targets are local browsing data, no required account and no usage telemetry. Each background connection should have a documented purpose. Security updates and filter updates need to stay visible to the user.

We also want to reduce cross-site fingerprinting. We'll test how much information sites can link across visits and whether protections break everyday tasks like editing images or joining a call.

## Where development starts

We're evaluating [Helium](https://github.com/imputnet/helium) and its [Windows build tools](https://github.com/imputnet/helium-windows) as a Chromium base. First we'll reproduce an unchanged build, then give Nuvra its own application identity and profile directory.

This repository currently contains the logo and development plan. There is no browser source or installer here yet.
