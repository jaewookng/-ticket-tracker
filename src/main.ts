import { mount } from "svelte";
import "./styles.css";
import App from "./App.svelte";
import Badge from "./components/Badge.svelte";

const target = document.getElementById("app")!;
// The recording badge is its own small window that opens index.html#badge.
const app = location.hash === "#badge" ? mount(Badge, { target }) : mount(App, { target });

export default app;
