$id-5103898391270391
title: Generic kernel and one remote FFI provider
date: 2026/12/15
source: @ottojung
kind: requirement

Deploy the generic kernel and its auxiliary native capabilities in two
containers: one kernel, one FFI provider. The provider uses the existing
OS-backed shared RAM object for buffer exchange and existing typed HTTP
calls for scalars; no custom kernel executable or application-specific
kernel code is required. Run auxiliary native background workers within
the provider container, not separate sender or collector containers.
Allocation and protection of shared RAM ranges remain software concerns.
