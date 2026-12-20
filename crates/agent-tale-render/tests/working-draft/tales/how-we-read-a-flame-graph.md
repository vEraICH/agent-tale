---
title: How we read a flame graph
date: 2026-12-09
cover: /images/cover-flame-graph.svg
coverAlt: Four stacked bars, each shorter than the one under it, on a grey-violet ground.
author: tomas-reyes
description: Start from the widest bar and ask who called it. A short method for a tired afternoon.
tags: [Debugging, Performance]
series: Debugging notes
seriesOrder: 1
---
Start from the widest bar. Ask who called it. Then ask whether it had to wait. Most of the time, that is the whole method.
