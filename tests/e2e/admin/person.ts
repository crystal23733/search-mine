import {
  expect,
  type Browser,
  type BrowserContext,
  type Page,
} from "@playwright/test";
import { generateKeyPairSync, randomBytes, randomUUID } from "node:crypto";

/** One operator with their own browser, address and passkey device. */
export interface Person {
  page: Page;
  context: BrowserContext;
  /** Everything the page asked for outside this site, and every policy violation. */
  strayed: string[];
  authenticator: {
    verify(allowed: boolean): Promise<void>;
    replace(): Promise<void>;
    /** Keeps a passkey for this site that the console never stored. */
    plant(): Promise<void>;
  };
  close(): Promise<void>;
}

export async function person(
  browser: Browser,
  options: Parameters<Browser["newContext"]>[0] = {},
): Promise<Person> {
  const context = await browser.newContext({
    ...options,
    ignoreHTTPSErrors: true,
    extraHTTPHeaders: { "x-fixture-source": randomUUID() },
  });
  const page = await context.newPage();
  const strayed: string[] = [];
  page.on("request", (request) => {
    if (!request.url().startsWith("https://localhost:8444/"))
      strayed.push(request.url());
  });
  page.on("console", (message) => {
    if (/Content.Security.Policy|Trusted ?Type/i.test(message.text()))
      strayed.push(message.text());
  });
  page.on("pageerror", (error) => strayed.push(String(error)));

  const devtools = await context.newCDPSession(page);
  await devtools.send("WebAuthn.enable");
  const add = async () =>
    (
      await devtools.send("WebAuthn.addVirtualAuthenticator", {
        options: {
          protocol: "ctap2",
          transport: "internal",
          hasResidentKey: true,
          hasUserVerification: true,
          isUserVerified: true,
          automaticPresenceSimulation: true,
        },
      })
    ).authenticatorId;
  let authenticatorId = await add();
  return {
    page,
    context,
    strayed,
    authenticator: {
      verify: async (allowed) => {
        await devtools.send("WebAuthn.setUserVerified", {
          authenticatorId,
          isUserVerified: allowed,
        });
      },
      /** Another device, which does not have this person's passkey. */
      replace: async () => {
        await devtools.send("WebAuthn.removeVirtualAuthenticator", {
          authenticatorId,
        });
        authenticatorId = await add();
      },
      plant: async () => {
        const { privateKey } = generateKeyPairSync("ec", {
          namedCurve: "P-256",
        });
        const user = Buffer.from(randomUUID().replaceAll("-", ""), "hex");
        await devtools.send("WebAuthn.addCredential", {
          authenticatorId,
          credential: {
            credentialId: randomBytes(16).toString("base64"),
            isResidentCredential: true,
            rpId: "localhost",
            privateKey: privateKey
              .export({ format: "der", type: "pkcs8" })
              .toString("base64"),
            userHandle: user.toString("base64"),
            signCount: 0,
          },
        });
      },
    },
    close: () => context.close(),
  };
}

export async function register(
  who: Person,
  code: string,
  name: string,
  device: string,
) {
  const { page } = who;
  await page.goto("/");
  await page.getByRole("button", { name: "초대 코드로 등록" }).click();
  await page.getByLabel("초대 코드").fill(code);
  await page.getByRole("button", { name: "다음" }).click();
  await expect(
    page.getByRole("heading", { name: "운영자 등록" }),
  ).toBeVisible();
  await page.getByLabel("표시 이름").fill(name);
  await page.getByLabel("이 기기의 이름").fill(device);
  await page.getByRole("button", { name: "패스키 등록" }).click();
  await expect(
    page.getByRole("heading", { name: "대시보드", level: 1 }),
  ).toBeVisible();
}

export async function signIn(who: Person) {
  await who.page.goto("/");
  await who.page.getByRole("button", { name: "패스키로 로그인" }).click();
}

export async function reauthenticate(page: Page) {
  await page.getByRole("button", { name: "패스키로 재인증" }).click();
  await expect(page.getByText("패스키 확인됨")).toBeVisible();
}

export async function skip(page: Page, seconds: number) {
  const reply = await page.request.post(`/__fixture/clock/${seconds}`);
  expect(reply.status()).toBe(204);
}
