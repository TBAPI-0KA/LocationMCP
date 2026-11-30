import { afterEach, expect, test } from "bun:test";
import type { ServiceConfig } from "../../src/config.ts";
import type { IRunningService } from "../../src/service.ts";
import { startService } from "../../src/service.ts";
import type { TestContainer } from "../support.ts";
import { BASE_CONFIG, createTestContainer, waitFor } from "../support.ts";

const services: IRunningService[] = [];

afterEach(async (): Promise<void> => {
	await Promise.all(
		services
			.splice(0)
			.map((service: IRunningService): Promise<void> => service.shutdown()),
	);
});

function start(config: ServiceConfig): IRunningService {
	const { container }: TestContainer = createTestContainer({ config });
	const service: IRunningService = startService(container);
	services.push(service);
	return service;
}

// Bun applies idleTimeout to a connection once it has been used: a connection that never sends
// a byte is closed after about 12 seconds whatever the setting. Bun checks idleness every 4
// seconds, so a 1 second timeout closes within 4 to 8 seconds, where the 10 second default
// would take about 12.
test("closes a connection that stays silent after a request for longer than the idle timeout", async () => {
	const service: IRunningService = start({
		...BASE_CONFIG,
		http: { ...BASE_CONFIG.http, idle_timeout_ms: 1000 },
	});
	let answered: boolean = false;
	let closed: boolean = false;
	const socket: Bun.Socket = await Bun.connect({
		hostname: "127.0.0.1",
		port: service.port,
		socket: {
			data(): void {
				answered = true;
			},
			close(): void {
				closed = true;
			},
		},
	});
	try {
		socket.write("GET /health HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n");
		await waitFor((): boolean => answered);
		const answeredAt: number = Date.now();
		await waitFor((): boolean => closed, 9000);
		expect(Date.now() - answeredAt).toBeGreaterThanOrEqual(900);
	} finally {
		socket.end();
	}
}, 15000);

test("keeps a connection that asks for something within the timeout", async () => {
	const service: IRunningService = start(BASE_CONFIG);
	const response: Response = await fetch(
		`http://127.0.0.1:${String(service.port)}/health`,
	);
	expect(response.status).toBe(200);
});
