// Temporary Task 3 test page: proves the window sits behind the desktop icons.
document.getElementById("root")!.style.background = "linear-gradient(135deg, #1e3a8a, #9333ea, #f97316)";
const label = document.createElement("h1");
label.textContent = "PaperLite test";
label.style.cssText = "color:white;font:700 64px system-ui;position:fixed;bottom:80px;right:80px;margin:0";
document.body.append(label);
export {};
