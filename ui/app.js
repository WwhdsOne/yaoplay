"use strict";
const $ = id => document.getElementById(id);
let words = {};
const t = key => words[key] ?? key;
const labels = [];
const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
while (walker.nextNode()) {
  const node = walker.currentNode;
  const key = node.nodeValue.trim();
  if (/\p{Script=Han}/u.test(key) && !node.parentElement.closest("script, .brand")) {
    labels.push(() => node.nodeValue = t(key).replace("@VERSION@", "/*VERSION*/"));
  }
}
document.querySelectorAll("[placeholder]").forEach(el => {
  const key = el.placeholder;
  labels.push(() => el.placeholder = t(key));
});
let locale = "zh-CN";
window.localize = (code, dictionary) => {
  words = dictionary;
  locale = document.documentElement.lang = $("language").value = code;
  document.title = t("遥映 YaoPlay");
  $("language").ariaLabel = t("语言");
  labels.forEach(update => update());
  document.querySelectorAll(".close").forEach(el => el.ariaLabel = t("关闭"));
  document.querySelector("#pair-form [type=submit]").textContent = t("开始配对");
  $("saved").textContent = "";
  $("toast").hidden = true;
  show(active);
};
const pending = new Map();
let serial = 0;
function request(action, fields = {}) {
  return new Promise((resolve, reject) => {
    const seq = ++serial;
    pending.set(seq, { resolve, reject });
    window.ipc.postMessage(JSON.stringify([seq, { action, ...fields }]));
  });
}
window.receive = (seq, reply) => {
  const job = pending.get(seq);
  pending.delete(seq);
  if ("Err" in reply) job.reject(t(reply.Err));
  else job.resolve(reply.Ok);
};

let timer;
function notify(text) {
  const el = $("toast");
  el.textContent = t(text);
  el.hidden = false;
  clearTimeout(timer);
  timer = setTimeout(() => el.hidden = true, 4400);
}

function button(text, onClick, style = "") {
  const el = document.createElement("button");
  el.textContent = t(text);
  el.className = style;
  el.onclick = onClick;
  return el;
}
document.querySelectorAll("dialog").forEach(dialog => {
  const close = button("", () => dialog.close(), "close");
  close.ariaLabel = "关闭";
  close.innerHTML = '<svg><use href="#cross"/></svg>';
  dialog.append(close);
});
document.querySelectorAll("[data-open]").forEach(el => {
  el.onclick = () => $(el.dataset.open).showModal();
});

const profile = $("profile");
function displayProfile(p) {
  profile.elements.height.value = p.height;
  profile.elements.fps.value = p.fps;
  profile.elements.bitrate.value = p.bitrate;
  profile.elements.fullscreen.checked = p.fullscreen;
}
let savedProfile, revision = 0;
async function saveProfile() {
  const current = ++revision;
  const {height, fps, bitrate, fullscreen} = profile.elements;
  $("saved").textContent = t("正在保存…");
  try {
    const result = await request("save", {profile: {
      height: +height.value, fps: +fps.value, bitrate: +bitrate.value, fullscreen: fullscreen.checked
    }});
    savedProfile = result.profile;
    if (current === revision) $("saved").textContent = t("已保存");
  } catch (error) {
    if (current === revision) {
      if (savedProfile) displayProfile(savedProfile);
      $("saved").textContent = t("未保存");
      notify(error);
    }
  }
}
profile.onchange = saveProfile;
$("defaults").onclick = () => { profile.reset(); saveProfile(); };

let consoles = [], nearby = [], active;
const model = host => host.ps5 ? "PS5" : "PS4";
const label = host => host.name || model(host);
const match = (a, b) => a.id === b.id && a.ip === b.ip && a.ps5 === b.ps5;
function show(host) {
  active = host;
  $("new").hidden = !!host;
  $("paired").hidden = !host;
  const live = host && nearby.find(h => match(h, host));
  const status = live ? (live.standby ? "待机中" : "在线") : "已配对";
  $("status").textContent = host ? model(host) + "  /  " + t(status) : "PS5  /  PS4";
  $("title").textContent = host ? label(host) : t("连接你的主机");
  $("description").textContent = host ? [host.ip, live?.game].filter(Boolean).join("　·　")
    : t("将主机与 Mac 接入同一网络，开启遥控游玩。");
}

async function wake(host, el) {
  el.disabled = true;
  try {
    await request("wake", {id: host.id});
    $("hint").textContent = t("唤醒请求已发送。主机开机后，选择主机并开始串流。");
  } catch (error) {
    $("hint").textContent = error;
  } finally {
    el.disabled = false;
  }
}

function confirmRemoval(host) {
  $("confirm-text").textContent = t("从本机移除「{name}」和钥匙串中的配对密钥？下次连接需要重新配对。").replace("{name}", () => label(host));
  $("cancel").onclick = () => $("forget").close();
  $("remove").onclick = async () => {
    $("remove").disabled = true;
    try {
      const result = await request("forget", {id: host.id});
      consoles = result.consoles;
      if (active?.id === host.id) show(consoles[0]);
      renderDevices();
      $("hint").textContent = t(result.warning || "已移除主机。");
    } catch (error) {
      $("hint").textContent = error;
    } finally {
      $("remove").disabled = false;
      $("forget").close();
    }
  };
  $("forget").showModal();
}

function renderDevices() {
  const list = $("list");
  list.replaceChildren();
  for (const host of [...consoles, ...nearby.filter(h => !consoles.some(c => match(h, c)))]) {
    const paired = consoles.includes(host);
    const live = nearby.find(h => match(h, host));
    const row = document.createElement("div");
    row.className = "device";
    const info = document.createElement("div");
    const name = document.createElement("strong");
    const line = document.createElement("span");
    name.textContent = label(host);
    const changed = !paired && consoles.some(c => c.id === host.id && c.ip !== host.ip);
    line.textContent = [model(host), host.ip, t(changed ? "地址已更改，请重新配对。" :
      live ? (live.standby ? "待机中" : "在线") : "已配对")].join(" · ");
    info.append(name, line);
    row.append(info);
    if (paired) {
      row.append(button("移除", () => confirmRemoval(host)),
        button("唤醒", e => wake(host, e.currentTarget)),
        button("选择", () => { show(host); $("devices").close(); }, "primary"));
    } else {
      row.append(button("配对", () => pair(host), "primary"));
    }
    list.append(row);
  }
}

async function scan() {
  if ($("refresh").disabled) return;
  $("refresh").disabled = true;
  $("hint").textContent = t("正在搜索局域网中的 PS5 和 PS4…");
  try {
    nearby = await request("scan");
    renderDevices();
    show(active);
    $("hint").textContent = nearby.length ? t("找到 {n} 台主机。").replace("{n}", nearby.length) :
      t("未发现主机。请确认主机已开机、已开启遥控游玩，并与 Mac 位于同一局域网。也可以手动输入 IP 地址。");
  } catch (error) {
    $("hint").textContent = error;
  } finally {
    $("refresh").disabled = false;
  }
}
$("refresh").onclick = scan;
$("discover").onclick = $("manage").onclick = () => {
  renderDevices();
  $("devices").showModal();
  scan();
};

const form = $("pair-form");
const fields = form.elements;
function pair(host) {
  form.reset();
  fields.ip.value = host?.ip || "";
  fields.model.value = host?.ps5 === false ? "ps4" : "ps5";
  fields.model.onchange();
  $("pair-error").textContent = "";
  $("pair").showModal();
  (host ? fields.account : fields.ip).focus();
}
fields.model.onchange = () => {
  $("path").textContent = t(fields.model.value === "ps5" ?
    "PS5　设置 → 系统 → 遥控游玩 → 连接设备" : "PS4　设置 → 遥控游玩连接设置 → 添加设备");
};
$("manual").onclick = $("add").onclick = () => pair();
$("pair").onclose = () => form.reset();
$("pair").oncancel = e => { if (form.inert) e.preventDefault(); };
form.onsubmit = async event => {
  event.preventDefault();
  const close = $("pair").querySelector(".close");
  const submit = form.querySelector("[type=submit]");
  submit.textContent = t("正在配对…");
  form.inert = close.disabled = true;
  $("pair-error").textContent = "";
  try {
    consoles = (await request("pair", {ip: fields.ip.value.trim(), ps5: fields.model.value === "ps5",
      account: fields.account.value.trim(), pin: fields.pin.value})).consoles;
    $("pair").close();
    $("devices").close();
    show(consoles[0]);
    notify("配对成功，现在可以开始串流。");
  } catch (error) {
    $("pair-error").textContent = error;
  } finally {
    fields.pin.value = "";
    submit.textContent = t("开始配对");
    form.inert = close.disabled = false;
  }
};
$("stream").onclick = async () => {
  $("language").disabled = $("paired").inert = $("quality").inert = true;
  $("status").textContent = t("播放器运行中");
  try {
    await request("play", {id: active.id});
  } catch (error) {
    notify(error);
  } finally {
    $("language").disabled = $("paired").inert = $("quality").inert = false;
    nearby = [];
    show(active);
  }
};

window.localize("zh-CN", {});
$("language").onchange = async event => {
  const select = event.target;
  select.disabled = true;
  try {
    await request("language", {language: select.value});
  } catch (error) {
    select.value = locale;
    notify(error);
  } finally {
    select.disabled = false;
  }
};
request("load").then(state => {
  consoles = state.consoles;
  savedProfile = state.profile;
  displayProfile(savedProfile);
  show(consoles[0]);
}).catch(notify);
