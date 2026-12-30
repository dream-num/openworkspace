import { expect } from "@playwright/test";
import type { APIRequestContext } from "@playwright/test";
import { DEVICE_SEEN_ROUTE, DEVICE_WORK_ROUTE } from "../../modules/copilot/contracts/devices";
import type {
  DeviceBind,
  DeviceBound,
  DeviceModel,
  DeviceSaid,
  DeviceTold,
  DeviceUpdate,
  DeviceWork,
  DeviceWorkAnswer,
} from "../../modules/copilot/contracts/devices";
import { SERVER } from "./workspace";

/*
 * A stand-in for the desktop client on "Mac mini" with a program that works for its person (decision 0152), as far as
 * the server and the page see it. It connects the program over HTTP as that client does, says that its computer is
 * there, takes the turns and answers them. No program is started and nothing leaves this machine.
 */

export const deviceModels: DeviceModel[] = [
  {
    id: "stub-large",
    name: "Stub Large",
    efforts: ["low", "medium", "high"],
    effort: "medium",
    speeds: [{ id: "fast", name: "Fast" }],
    preset: true,
  },
  { id: "stub-small", name: "Stub Small", efforts: ["low", "medium"], effort: "low" },
];

export class Computer {
  private constructor(
    private readonly request: APIRequestContext,
    private readonly address: string,
    readonly id: string,
    private readonly key: string,
  ) {}

  /** `address` is the server itself: a preview of the page passes on only what the page asks for. */
  static async connect(request: APIRequestContext, address = SERVER, program: Partial<DeviceBind> = {}) {
    const input: DeviceBind = {
      device: "computer-of-the-test",
      deviceName: "Mac mini",
      agent: "codex",
      version: "1.2.3",
      folder: "website",
      models: deviceModels,
      ...program,
    };
    const { device, key } = (await post(
      request,
      `${address}/workspace-api/capabilities/copilot.device.bind`,
      input,
    )) as DeviceBound;
    return new Computer(request, address, device.id, key);
  }
  /** What only this computer may turn on. */
  allow(change: Omit<DeviceUpdate, "id" | "key">) {
    return post(this.request, `${this.address}/workspace-api/capabilities/copilot.device.update`, {
      id: this.id,
      key: this.key,
      ...change,
    });
  }
  seen(report: object = {}) {
    return post(this.request, this.address + DEVICE_SEEN_ROUTE, { id: this.id, key: this.key, ...report }) as Promise<{
      tasks: string[];
    }>;
  }
  /** Waits for a turn and takes it. */
  async take(): Promise<Turn> {
    let task: string | undefined;
    await expect(async () => {
      [task] = (await this.seen()).tasks;
      expect(task).toBeTruthy();
    }).toPass({ timeout: 15_000 });
    const work = (ask: object) =>
      post(this.request, this.address + DEVICE_WORK_ROUTE, {
        id: this.id,
        key: this.key,
        task,
        ...ask,
      }) as Promise<DeviceWorkAnswer>;
    const taken = await work({});
    expect(taken.work).toBeDefined();
    return new Turn(taken.work!, (ask) => work({ attempt: taken.work!.attempt, ...ask }));
  }
}

async function post(request: APIRequestContext, address: string, data: object) {
  const response = await request.post(address, { data });
  expect(response.ok(), `${address}: ${await response.text()}`).toBeTruthy();
  return response.json();
}

export class Turn {
  private seq = 0;
  private after = 0;
  constructor(
    readonly work: DeviceWork,
    private readonly exchange: (ask: object) => Promise<DeviceWorkAnswer>,
  ) {}
  async say(...messages: DeviceSaid[]) {
    return this.exchange({ after: this.after, said: messages.map((message) => ({ seq: ++this.seq, message })) });
  }
  /** What the server answers to a call or a question, which may take until its person decided. */
  async told<Type extends DeviceTold["type"]>(type: Type): Promise<Extract<DeviceTold, { type: Type }>> {
    let found: DeviceTold | undefined;
    await expect(async () => {
      const { told } = await this.exchange({ after: this.after, wait: 2 });
      this.after = told.at(-1)?.seq ?? this.after;
      found = told.map((entry) => entry.message).find((message) => message.type === type);
      expect(found).toBeDefined();
    }).toPass({ timeout: 20_000 });
    return found as Extract<DeviceTold, { type: Type }>;
  }
  async answer(text: string) {
    await this.say(
      { type: "text", message: "answer", delta: text },
      { type: "said", message: "answer", text },
      { type: "done", state: "done", answer: text },
    );
  }
}
