import asyncio
import json
import os
import subprocess
import sys
import tempfile
from pathlib import Path

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

TOOLS = Path(__file__).resolve().parents[1]


async def exercise():
    server = StdioServerParameters(command=sys.executable, args=[str(TOOLS / "polychrome_mcp.py")], env=dict(os.environ, POLYCHROME_DEMO="1"))
    async with stdio_client(server) as streams, ClientSession(*streams) as client:
        await client.initialize()
        assert len((await client.list_tools()).tools) >= 5

        async def call(name, **args):
            reply = await client.call_tool(name, args)
            assert not reply.isError, reply.content
            return json.loads(reply.content[0].text)

        for _ in range(30):
            await asyncio.sleep(0.4)
            reply = await client.call_tool("status", {})
            if not reply.isError:
                state = json.loads(reply.content[0].text)
                if state["screens"] and state["screens"][0]["frames"] and state["readings"]:
                    break
        else:
            raise AssertionError(reply.content)
        assert state["demo"] and state["screens"][0]["size"] == [240, 240]
        screen = state["screens"][0]["key"]
        await call("set_display", screen=screen, brightness=48, readings=[state["readings"][0]["id"]])
        await call("set_lighting", device="demo:aura", effect="breeze", color=[20, 80, 240], speed=0.5, leds_per_fan=8)
        for args in [{"speed": 5}, {"brightness": -1}, {"color": [0, 0, 256]}, {"device": "missing"}]:
            assert (await client.call_tool("set_lighting", {"device": "demo:aura", "effect": "static", **args})).isError
        await call("set_game_color", game="PolyChrome.exe", color=[10, 20, 30])
        await call("set_heat", start_c=40)
        await asyncio.sleep(2)
        state = await call("status")
        device = next(d for d in state["devices"] if d["key"] == "demo:aura")
        assert device["effect"] == "Breathing" and device["variant"] == 1
        assert device["source"].startswith("CPU "), device
        assert state["screens"][0]["brightness"] == 48
        await call("set_heat", start_c=None)
        await asyncio.sleep(0.2)
        assert any(d["source"] == "Game colour: polychrome.exe" for d in (await call("status"))["devices"])
        await call("set_game_color", game="polychrome.exe", color=None)
        assert not (await call("status"))["game_colors"]
        print("MCP demo passed", len(state["devices"]), "devices,", state["screens"][0]["frames"], "LCD frames")


if __name__ == "__main__":
    with tempfile.TemporaryDirectory() as folder:
        settings = {"emulated": ["screen:id-cooling-fx-lcd-screen"], "icue_pipes": False, "openrgb": False}
        Path(folder, "settings.json").write_text(json.dumps(settings))
        env = dict(os.environ, POLYCHROME_DEMO="1", POLYCHROME_DATA=folder)
        with subprocess.Popen([Path(sys.argv[1]).resolve(), "--agents"], env=env, creationflags=subprocess.CREATE_NO_WINDOW) as app:
            try:
                asyncio.run(asyncio.wait_for(exercise(), timeout=30))
            finally:
                app.terminate()
