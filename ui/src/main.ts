import { mount } from "svelte";

import { api } from "./api";
import App from "./App.svelte";
import "./styles/reset.css";
import "./styles/theme.css";
import "./styles/themes/light.css";
import "./styles/themes/dark.css";
import "./styles/base.css";
import "./styles/controls.css";
import { startTheme } from "./theme";

startTheme();
mount(App, { target: document.getElementById("app")! });

// While developing, to try the backend from the web inspector:
// await api.commands.addTask("x", null, null, "UTC")
if (import.meta.env.DEV) Object.assign(window, { api });
