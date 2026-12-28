//! Reading PresentMon's CSV, as written with `--v1_metrics --qpc_time`.

use anyhow::{Context as _, Result, bail};

use crate::stats::Frame;

/// The frames of `csv`, which PresentMon wrote for one process.
pub fn parse_frames(csv: &str) -> Result<Vec<Frame>> {
    let mut lines = csv.lines();
    let header = lines.next().context("PresentMon's CSV is empty")?;
    let columns: Vec<&str> = header.trim_start_matches('\u{feff}').split(',').collect();
    let column = |name: &str| {
        columns
            .iter()
            .position(|column| column.eq_ignore_ascii_case(name))
            .with_context(|| {
                format!("PresentMon's CSV has no {name} column; it needs --v1_metrics --qpc_time")
            })
    };
    let (swap_chain, dropped, between, presented_at) = (
        column("SwapChainAddress")?,
        column("Dropped")?,
        column("msBetweenDisplayChange")?,
        column("QPCTime")?,
    );
    let mut frames = Vec::new();
    for (number, line) in lines
        .enumerate()
        .filter(|(_, line)| !line.trim().is_empty())
    {
        let fields: Vec<&str> = line.split(',').collect();
        let field = |index: usize| {
            fields
                .get(index)
                .map(|field| field.trim())
                .with_context(|| format!("line {} of PresentMon's CSV is short", number + 2))
        };
        let address = field(swap_chain)?;
        let frame = Frame {
            swap_chain: u64::from_str_radix(address.trim_start_matches("0x"), 16)
                .with_context(|| format!("SwapChainAddress on line {}", number + 2))?,
            presented_at: field(presented_at)?
                .parse()
                .with_context(|| format!("QPCTime on line {}", number + 2))?,
            dropped: match field(dropped)? {
                "0" => false,
                "1" => true,
                other => bail!("Dropped is {other:?} on line {}", number + 2),
            },
            ms_between_display_change: field(between)?
                .parse()
                .with_context(|| format!("msBetweenDisplayChange on line {}", number + 2))?,
        };
        frames.push(frame);
    }
    Ok(frames)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The header and three rows of `Tests/Gold/test_case_0_v1.csv` from PresentMon v2.6.1 (MIT, Intel),
    /// plus a dropped frame from the same file.
    const GOLD: &str = "\u{feff}Application,ProcessID,SwapChainAddress,Runtime,SyncInterval,PresentFlags,Dropped,TimeInSeconds,msInPresentAPI,msBetweenPresents,AllowsTearing,PresentMode,msUntilRenderComplete,msUntilDisplayed,msBetweenDisplayChange,msFlipDelay,msUntilRenderStart,msGPUActive,msGPUVideoActive,msSinceInput,QPCTime
dwm.exe,1268,0x00000224B280A1C0,DXGI,1,0,0,0.34900300000000,0.08930000000000,16.47540000000000,0,Hardware: Legacy Flip,0.06730000000000,16.42960000000000,16.63730000000000,0.00000000000000,-15.44710000000000,1.07520000000000,0.00000000000000,0.00000000000000,2076674276
dwm.exe,1268,0x00000224B280A1C0,DXGI,1,0,0,0.38240730000000,0.15240000000000,33.40430000000000,0,Hardware: Legacy Flip,0.09120000000000,16.35760000000000,33.33230000000000,0.00000000000000,-33.33700000000000,1.21050000000000,0.00000000000000,0.00000000000000,2077008319
dwm.exe,1268,0x00000224B280A1C0,DXGI,1,0,0,0.48277800000000,0.12220000000000,100.37070000000000,0,Hardware: Legacy Flip,0.12380000000000,16.05180000000000,100.06489999999999,0.00000000000000,-100.27950000000000,1.16400000000000,0.00000000000000,0.00000000000000,2078012026
Presenter.exe,10792,0x0000020979A6D5F8,D3D9,-1,0,1,0.54950290000000,16.47160000000000,16.88080000000000,0,Composed: Copy with GPU GDI,16.72180000000000,0.00000000000000,0.00000000000000,0.00000000000000,16.54790000000000,0.17390000000000,0.00000000000000,0.00000000000000,2078679275
";

    #[test]
    fn reads_the_present_time_whether_dropped_and_the_display_interval() {
        let frames = parse_frames(GOLD).unwrap();
        assert_eq!(frames.len(), 4);
        assert_eq!(
            frames[0],
            Frame {
                swap_chain: 0x0000_0224_B280_A1C0,
                presented_at: 2_076_674_276,
                dropped: false,
                ms_between_display_change: 16.6373,
            }
        );
        assert!(frames[3].dropped);
    }

    #[test]
    fn says_which_options_are_missing() {
        let error = parse_frames("Application,ProcessID,Dropped\n").unwrap_err();
        assert!(format!("{error:#}").contains("--v1_metrics --qpc_time"));
    }
}
