import { mount } from "svelte";

import App from "./App.svelte";
import "./styles/reset.css";
import "./styles/theme.css";
import "./styles/base.css";

mount(App, { target: document.getElementById("app")! });
