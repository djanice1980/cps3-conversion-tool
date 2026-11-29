-- Made by cps3table.py: audits a Custom SH2 image against its table while it runs on MAME's dead-cart machine.
--   mame sfiii2n -rompath "@DIR@" -debug -debugger none -autoboot_script "@DIR@/audit.lua"
-- Play the program (or let it run), then close MAME. Findings are in "@DIR@/audit.txt":
--   EXEC <address>              the CPU executed a halfword the table does not call an instruction. On a security
--                               cart it would have executed garbage there: the table lacks an instruction.
--   READ <address> by pc <pc>   the program read, as data, a halfword the table calls an instruction. On a security
--                               cart the read returns the XORed value: the table calls data an instruction, or
--                               the program reads its own code (then the reads come from very few places).
local cpu = manager.machine.devices[":maincpu"]
local space = cpu.spaces["program"]
local dir = "@DIR@"
local f = io.open(dir .. "/audit.enc", "rb"); local enc = f:read("a"); f:close()
local out = io.open(dir .. "/audit.txt", "w")
local n = 0
for line in io.lines(dir .. "/audit.bp") do
  local a = tonumber(line, 16)
  if a then
    local id = cpu.debug:bpset(a, "1", "")
    cpu.debug:bpclear(id)        -- the action needs the breakpoint's own number: the next one set gets id + 1
    cpu.debug:bpset(a, "1", string.format('printf "EXEC %%08X",pc; bpdisable %X; g', id + 1))
    n = n + 1
  end
end
local seen, nread, reads = {}, 0, 0
local byte = string.byte
local function check(a)
  if byte(enc, ((a - 0x06000000) >> 1) + 1) == 1 and not seen[a] then
    seen[a] = true
    nread = nread + 1
    if nread <= 5000 then out:write(string.format("READ %08X by pc %08X\n", a, cpu.state["PC"].value)); out:flush() end
  end
end
cps3_audit_tap = space:install_read_tap(@LO@, @HI@ - 1, "cps3audit", function(offset, data, mask)
  reads = reads + 1
  if mask & 0xFFFF0000 ~= 0 then check(offset) end
  if mask & 0x0000FFFF ~= 0 then check(offset + 2) end
end)
cps3_audit_stop = emu.add_machine_stop_notifier(function()
  local nexec = 0
  for _, line in ipairs(manager.machine.debugger.consolelog) do
    local a = string.match(line, "EXEC (%x+)")
    if a then out:write("EXEC " .. a .. "\n"); nexec = nexec + 1 end
  end
  out:write(string.format("DONE %d data reads checked, %d breakpoints set: %d halfwords executed that are not in the table, "
    .. "%d instruction halfwords read as data\n", reads, n, nexec, nread))
  out:close()
end)
print("cps3table audit: " .. n .. " breakpoints, data reads watched in " .. string.format("%08X-%08X", @LO@, @HI@))
local nxt = os.getenv("CPS3_AUDIT_NEXT")
if nxt then dofile(nxt) end
