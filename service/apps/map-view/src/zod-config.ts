import { z } from "zod";

// Unless parsers are jitless, zod tries `new Function` when it builds an object schema. The host's
// script policy has no 'unsafe-eval', so the attempt is a CSP violation the host reports. main.ts
// imports this module first, before any module that builds a schema, the SDK's included.
z.config({ jitless: true });
