// Each probe tries one way to the timetable and says what happened:
//   { ok, note }   and keeps the raw answers in samples/ for later tests.
import { config, hasLogin } from "./config.mjs";
import { compact, plusDays } from "./dates.mjs";
import { Session, save } from "./http.mjs";

const school = encodeURIComponent(config.school);

/** Without a login: is the server there, and which doors does it have? */
export async function reach() {
  const s = new Session();
  const notes = [];
  const home = await s.request("/WebUntis/");
  notes.push(`front page ${home.status} in ${home.ms} ms`);
  // Without a session the old API still answers, with an error that says it exists.
  const rpc = await s.request(`/WebUntis/jsonrpc.do?school=${school}`, {
    method: "POST",
    json: { id: "1", method: "getLatestImportTime", jsonrpc: "2.0", params: {} },
  });
  notes.push(`jsonrpc.do ${rpc.status} ${rpc.data?.error ? `error ${rpc.data.error.code} "${rpc.data.error.message}"` : "(no JSON error)"}`);
  const rest = await s.request("/WebUntis/api/rest/view/v1/app/data");
  notes.push(`rest/view/v1/app/data without login: ${rest.status}`);
  const tokenless = await s.request("/WebUntis/api/token/new");
  notes.push(`api/token/new without login: ${tokenless.status}`);
  const pub = await s.request(`/WebUntis/api/public/timetable/weekly/pageconfig?type=1&date=${plusDays(new Date().toISOString().slice(0, 10), 0)}`);
  notes.push(`public weekly page config: ${pub.status}`);
  save("reach", { home: home.status, rpc: rpc.data, rest: rest.status, tokenless: tokenless.status, pub: pub.status });
  return { ok: home.status < 500, note: notes.join("\n      ") };
}

/** The documented JSON-RPC API: session cookie, then getTimetable. */
export async function jsonrpc(week) {
  if (!hasLogin()) return { ok: false, note: "no login set (see .env.example)" };
  const s = new Session();
  const call = (method, params) =>
    s.request(`/WebUntis/jsonrpc.do?school=${school}`, { method: "POST", json: { id: "1", method, params, jsonrpc: "2.0" } });
  const auth = await call("authenticate", { user: config.user, password: config.password, client: "untis-lab" });
  if (auth.data?.error) return { ok: false, note: `login refused: ${auth.data.error.code} ${auth.data.error.message}` };
  const { personType, personId, klasseId } = auth.data.result;
  const notes = [`logged in; person type ${personType}, id ${personId}, class ${klasseId}`];
  save("jsonrpc-authenticate", auth.data);
  const grid = await call("getTimegridUnits", {});
  notes.push(`time grid: ${grid.data?.error ? grid.data.error.message : `${grid.data.result.length} days`}`);
  save("jsonrpc-timegrid", grid.data);
  const options = {
    element: { id: personId, type: personType },
    startDate: Number(compact(week)),
    endDate: Number(compact(plusDays(week, 4))),
    showSubstText: true,
    showInfo: true,
    showLsText: true,
    klasseFields: ["id", "name", "longname"],
    roomFields: ["id", "name", "longname"],
    subjectFields: ["id", "name", "longname"],
    teacherFields: ["id", "name", "longname"],
  };
  const table = await call("getTimetable", { options });
  let ok = false;
  if (table.data?.error) notes.push(`timetable: ${table.data.error.code} ${table.data.error.message}`);
  else {
    ok = true;
    notes.push(`timetable: ${table.data.result.length} lessons`);
  }
  save("jsonrpc-timetable", table.data);
  const kl = await call("getTimetable", { options: { ...options, element: { id: klasseId, type: 1 } } });
  notes.push(kl.data?.error ? `class timetable: ${kl.data.error.message}` : `class timetable: ${kl.data.result.length} lessons`);
  if (!kl.data?.error) save("jsonrpc-class-timetable", kl.data);
  await call("logout", {});
  return { ok, note: notes.join("\n      ") };
}

/** What the web page itself does: form login, a token, then the REST "view" API. */
export async function rest(week) {
  if (!hasLogin()) return { ok: false, note: "no login set (see .env.example)" };
  const s = new Session();
  const notes = [];
  await s.request("/WebUntis/");
  const login = await s.request("/WebUntis/j_spring_security_check", {
    method: "POST",
    form: { school: config.school, j_username: config.user, j_password: config.password, token: "" },
  });
  notes.push(`form login ${login.status}${login.data?.state ? ` state ${login.data.state}` : ""}${login.data?.message ? ` "${login.data.message}"` : ""}`);
  if (!s.cookies.has("JSESSIONID") || login.data?.state === "NOTFOUND" || login.data?.message) {
    return { ok: false, note: notes.join("\n      ") };
  }
  const token = await s.request("/WebUntis/api/token/new");
  if (token.status === 200 && token.text && !token.text.startsWith("<")) s.bearer = token.text.replaceAll('"', "");
  notes.push(`token ${token.status}${s.bearer ? " (got one)" : ""}`);
  const data = await s.request("/WebUntis/api/rest/view/v1/app/data");
  notes.push(`app data ${data.status}`);
  save("rest-app-data", data.data ?? { text: data.text.slice(0, 200) });
  const user = data.data?.user?.person ?? data.data?.user;
  const id = user?.id;
  notes.push(`person id ${id ?? "unknown"}`);
  const query = new URLSearchParams({
    start: week,
    end: plusDays(week, 4),
    format: "1",
    resourceType: "STUDENT",
    resources: String(id ?? ""),
    periodTypes: "",
    timetableType: "MY_TIMETABLE",
    layout: "START_TIME",
  });
  const table = await s.request(`/WebUntis/api/rest/view/v1/timetable/entries?${query}`);
  notes.push(`timetable entries ${table.status}`);
  save("rest-timetable", table.data ?? { text: table.text.slice(0, 200) });
  let ok = false;
  if (table.status === 200 && table.data) {
    const days = table.data.days ?? [];
    ok = true;
    notes.push(`${days.length} days, ${days.reduce((n, d) => n + (d.gridEntries?.length ?? 0), 0)} entries`);
  }
  return { ok, note: notes.join("\n      ") };
}

/** More of the documented API: colors, holidays, school years, and how far one request reaches. */
export async function extras(week) {
  if (!hasLogin()) return { ok: false, note: "no login set (see .env.example)" };
  const s = new Session();
  const call = (method, params = {}) =>
    s.request(`/WebUntis/jsonrpc.do?school=${school}`, { method: "POST", json: { id: "1", method, params, jsonrpc: "2.0" } });
  const auth = await call("authenticate", { user: config.user, password: config.password, client: "untis-lab" });
  if (auth.data?.error) return { ok: false, note: `login refused: ${auth.data.error.code} ${auth.data.error.message}` };
  const { personType, personId } = auth.data.result;
  const notes = [];
  for (const method of ["getSubjects", "getHolidays", "getSchoolyears", "getCurrentSchoolYear", "getStatusData", "getLatestImportTime"]) {
    const r = await call(method);
    notes.push(`${method}: ${r.data?.error ? `${r.data.error.code} ${r.data.error.message}` : Array.isArray(r.data.result) ? `${r.data.result.length} items` : "ok"}`);
    save(`extras-${method}`, r.data);
  }
  // How far one request reaches: 1, 4 and 12 weeks, and a week long past.
  for (const [label, from, days] of [["4 weeks", week, 27], ["12 weeks", week, 83], ["a week a year ago", plusDays(week, -364), 4]]) {
    const r = await call("getTimetable", {
      options: {
        element: { id: personId, type: personType },
        startDate: Number(compact(from)),
        endDate: Number(compact(plusDays(from, days))),
        klasseFields: ["name"], roomFields: ["name"], subjectFields: ["name", "longname"], teacherFields: ["name"],
      },
    });
    notes.push(`${label}: ${r.data?.error ? `${r.data.error.code} ${r.data.error.message}` : `${r.data.result.length} lessons`}`);
  }
  await call("logout");
  return { ok: true, note: notes.join("\n      ") };
}

/** Which teacher entries come without a full name, and can it be had elsewhere?
    Looks at the given week and the next, one's own and the class's. */
export async function teachers(week) {
  if (!hasLogin()) return { ok: false, note: "no login set (see .env.example)" };
  const s = new Session();
  const call = (method, params = {}) =>
    s.request(`/WebUntis/jsonrpc.do?school=${school}`, { method: "POST", json: { id: "1", method, params, jsonrpc: "2.0" } });
  const auth = await call("authenticate", { user: config.user, password: config.password, client: "untis-lab" });
  if (auth.data?.error) return { ok: false, note: `login refused: ${auth.data.error.code} ${auth.data.error.message}` };
  const { personType, personId, klasseId } = auth.data.result;
  const list = await call("getTeachers");
  const notes = [`getTeachers: ${list.data?.error ? `${list.data.error.code} ${list.data.error.message}` : `${list.data.result.length} teachers`}`];
  const entries = [];
  for (const [who, element] of [["mine", { id: personId, type: personType }], ["class", { id: klasseId, type: 1 }]]) {
    const r = await call("getTimetable", {
      options: {
        element,
        startDate: Number(compact(week)),
        endDate: Number(compact(plusDays(week, 11))),
        teacherFields: ["id", "name", "longname"],
      },
    });
    for (const lesson of r.data?.result ?? []) for (const te of lesson.te ?? []) entries.push({ who, lesson, te });
  }
  await call("logout");
  const full = new Set(entries.filter((e) => e.te.longname).map((e) => e.te.name));
  const odd = entries.filter((e) => !e.te.longname || e.te.orgid !== undefined);
  notes.push(`${entries.length} teacher entries, ${odd.length} replaced or without a full name`);
  for (const { who, lesson, te } of odd) {
    notes.push(
      `${who} ${lesson.date} ${lesson.startTime} code=${lesson.code ?? "-"} id=${te.id} name=${te.name} ` +
        `longname=${te.longname ? "yes" : "no"} org=${te.orgname ?? "-"} full name elsewhere=${full.has(te.orgname ?? te.name) ? "yes" : "no"}`,
    );
  }
  return { ok: true, note: notes.join("\n      ") };
}

/** What the app sees when a login is refused and when a session has ended. The
    refused login uses a made-up user name, never yours: no account can get
    locked by it. */
export async function errors() {
  if (!hasLogin()) return { ok: false, note: "no login set (see .env.example)" };
  const s = new Session();
  const call = (method, params = {}) =>
    s.request(`/WebUntis/jsonrpc.do?school=${school}`, { method: "POST", json: { id: "1", method, params, jsonrpc: "2.0" } });
  const said = (r) => (r.data?.error ? `${r.data.error.code} ${r.data.error.message}` : `no error (status ${r.status})`);
  const refused = await call("authenticate", { user: "untis-lab-no-such-user", password: "not-a-password", client: "untis-lab" });
  const notes = [`made-up user: ${said(refused)} (the app expects -8504)`];
  const auth = await call("authenticate", { user: config.user, password: config.password, client: "untis-lab" });
  if (auth.data?.error) return { ok: false, note: `your login was refused: ${said(auth)}` };
  await call("logout");
  const after = await call("getSchoolyears");
  notes.push(`call after logout: ${said(after)} (the app expects -8520, and logs in again)`);
  return { ok: refused.data?.error?.code === -8504 && after.data?.error?.code === -8520, note: notes.join("\n      ") };
}
